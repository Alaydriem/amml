use std::sync::Arc;

use windows::Win32::Foundation::{E_NOTIMPL, E_OUTOFMEMORY};
use windows::Win32::Graphics::Direct3D12::{
    D3D12_RESOURCE_DESC, D3D12_RESOURCE_STATE_COPY_SOURCE, D3D12_RESOURCE_STATE_RENDER_TARGET,
    D3D12_TEXTURE_COPY_LOCATION, D3D12_TEXTURE_COPY_LOCATION_0, D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
    D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX, ID3D12Device,
};
use windows::Win32::Graphics::Dxgi::{DXGI_ERROR_DEVICE_REMOVED, DXGI_ERROR_WAS_STILL_DRAWING};
use windows::core::HRESULT;

use super::{
    CaptureImage, CaptureJob, CaptureRead, D3d12Frame, PixelConverter, ReadbackBuffer, ReadbackImage, ReadbackSlot,
};

/// Copies the back buffer of a D3D12 frame for screenshots and capture stream frames. Render thread only. A fixed pool
/// of `SLOTS` read-back buffers: `request` records one copy for all the jobs of one capture point, and `poll` hands out
/// each copy the GPU has finished, without reading a pixel. A buffer is used again when nothing holds its image. A copy
/// that cannot be made, or is not finished within `MAX_WAIT_FRAMES` presents, gives its jobs back to fail. A
/// multisampled back buffer, or one in a format `PixelConverter` does not read, is not copied.
///
/// Dropped while the GPU still runs a copy, the pool leaks that buffer instead of releasing it.
pub struct D3d12Capture {
    slots: [ReadbackSlot; Self::SLOTS],
    // The last finished frame the pool was told of.
    completed: u64,
    // Each failure reason is logged once per session.
    warned: Vec<&'static str>,
}

impl Default for D3d12Capture {
    fn default() -> Self {
        Self::new()
    }
}

impl D3d12Capture {
    /// The read-back buffers of the pool. A copy holds its buffer until the worker has read it, so the pool covers the
    /// ring slots of the streams open at once (three streams of three for a video render), the queued copies of
    /// streams closed since, and screenshots. A buffer is made when it is first needed.
    pub const SLOTS: usize = 16;
    /// The presents a copy may wait for the GPU before it fails.
    pub const MAX_WAIT_FRAMES: u32 = 30;

    pub const fn new() -> Self {
        Self { slots: [const { ReadbackSlot::new() }; Self::SLOTS], completed: 0, warned: Vec::new() }
    }

    /// Records a copy of the back buffer of `frame`, as drawn so far, for `jobs`. `Err` gives the jobs back when no
    /// copy was recorded.
    pub fn request(
        &mut self,
        device: &ID3D12Device,
        frame: &D3d12Frame,
        jobs: Vec<CaptureJob>,
    ) -> Result<(), Vec<CaptureJob>> {
        if jobs.is_empty() {
            return Ok(());
        }
        // SAFETY: the back buffer is live.
        let desc = unsafe { frame.back_buffer().GetDesc() };
        if desc.SampleDesc.Count > 1 {
            self.warn("the back buffer is multisampled", E_NOTIMPL);
            return Err(jobs);
        }
        if !PixelConverter::supports(desc.Format.0 as u32) {
            self.warn("the back buffer format is not read", E_NOTIMPL);
            return Err(jobs);
        }
        self.drop_other_sizes(&desc);
        let completed = self.completed;
        let Some(at) = self.slots.iter().position(|slot| slot.is_free(completed)) else {
            self.note_full();
            return Err(jobs);
        };
        let buffer = match &self.slots[at].buffer {
            Some(buffer) => buffer.clone(),
            None => match ReadbackBuffer::new(device, &desc) {
                Ok(buffer) => Arc::new(buffer),
                Err(error) => {
                    self.warn("the read-back buffer could not be made", error.code());
                    return Err(jobs);
                }
            },
        };
        Self::record_copy(frame, &buffer);
        self.slots[at] = ReadbackSlot { buffer: Some(buffer), jobs, number: frame.number(), waited: 0, retired: false };
        Ok(())
    }

    /// Gives each copy the GPU has finished, now that it has finished frame `completed`, and each copy that failed.
    /// Call it once per present: a call counts as a present a copy has waited.
    pub fn poll(&mut self, completed: u64) -> Vec<CaptureRead> {
        self.completed = completed;
        let mut reads = Vec::new();
        for at in 0..Self::SLOTS {
            let slot = &mut self.slots[at];
            if slot.retired && slot.number <= completed {
                *slot = ReadbackSlot::new();
            }
            if slot.jobs.is_empty() {
                continue;
            }
            // A removed device reports every frame as finished, with nothing in the buffer.
            let removed = completed == u64::MAX;
            if !removed && slot.number > completed {
                slot.waited += 1;
                if slot.waited < Self::MAX_WAIT_FRAMES {
                    continue;
                }
            }
            let jobs = std::mem::take(&mut slot.jobs);
            let finished = !removed && slot.number <= completed;
            let image = slot
                .buffer
                .as_ref()
                .filter(|_| finished)
                .map(|buffer| CaptureImage::Mapped(Arc::new(ReadbackImage::new(buffer.clone()))));
            if removed {
                self.warn("the device was removed", DXGI_ERROR_DEVICE_REMOVED);
            } else if !finished {
                self.warn("the copy was not ready in time", DXGI_ERROR_WAS_STILL_DRAWING);
            }
            reads.push(CaptureRead { jobs, image });
        }
        reads
    }

    /// True when a buffer can take a copy now.
    pub fn has_free(&self) -> bool {
        self.slots.iter().any(|slot| slot.is_free(self.completed))
    }

    /// The copies of a present were skipped because no buffer was free.
    pub fn note_full(&mut self) {
        self.warn("no free read-back buffer", E_OUTOFMEMORY);
    }

    /// Gives the jobs of the copies recorded in frame `number`, which will not be read. `sent` says its list reached
    /// the queue: the GPU may then still write the buffers, which are kept until a `poll` says it is done.
    pub fn abandon(&mut self, number: u64, sent: bool) -> Vec<CaptureJob> {
        let mut jobs = Vec::new();
        for slot in self.slots.iter_mut().filter(|slot| slot.number == number) {
            jobs.append(&mut slot.jobs);
            if sent {
                slot.retired = true;
            } else {
                *slot = ReadbackSlot::new();
            }
        }
        jobs
    }

    /// Drops every buffer, for a surface loss or shutdown, and gives the jobs of the copies not yet handed out. A
    /// buffer the GPU may still write is kept until a `poll` says it is done; an image keeps its own buffer.
    pub fn release(&mut self) -> Vec<CaptureJob> {
        let mut jobs = Vec::new();
        for slot in &mut self.slots {
            jobs.append(&mut slot.jobs);
            if slot.number <= self.completed {
                *slot = ReadbackSlot::new();
            } else {
                slot.retired = true;
            }
        }
        jobs
    }

    // The buffers of another size or format than `source` that nothing uses.
    fn drop_other_sizes(&mut self, source: &D3D12_RESOURCE_DESC) {
        let completed = self.completed;
        for slot in &mut self.slots {
            if slot.is_free(completed) && slot.buffer.as_ref().is_some_and(|buffer| !buffer.holds(source)) {
                *slot = ReadbackSlot::new();
            }
        }
    }

    fn record_copy(frame: &D3d12Frame, buffer: &ReadbackBuffer) {
        D3d12Frame::record_transition(
            frame.list(),
            frame.back_buffer(),
            D3D12_RESOURCE_STATE_RENDER_TARGET,
            D3D12_RESOURCE_STATE_COPY_SOURCE,
        );
        let from = D3D12_TEXTURE_COPY_LOCATION {
            // SAFETY: the pointer is borrowed for the copy call and never released through this value.
            pResource: unsafe { std::mem::transmute_copy(frame.back_buffer()) },
            Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
        };
        let to = D3D12_TEXTURE_COPY_LOCATION {
            // SAFETY: as above.
            pResource: unsafe { std::mem::transmute_copy(buffer.resource()) },
            Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { PlacedFootprint: buffer.footprint() },
        };
        // SAFETY: the list is open, the source is in the copy source state, the buffer is in the copy destination
        // state for its whole life and was made for a texture of this size and format.
        unsafe { frame.list().CopyTextureRegion(&to, 0, 0, 0, &from, None) };
        D3d12Frame::record_transition(
            frame.list(),
            frame.back_buffer(),
            D3D12_RESOURCE_STATE_COPY_SOURCE,
            D3D12_RESOURCE_STATE_RENDER_TARGET,
        );
    }

    fn warn(&mut self, reason: &'static str, result: HRESULT) {
        if self.warned.contains(&reason) {
            return;
        }
        self.warned.push(reason);
        curia::warn!("frame capture copy failed", { reason: reason, hresult: format!("{:#x}", result.0) });
    }
}

impl Drop for D3d12Capture {
    fn drop(&mut self) {
        let completed = self.completed;
        for slot in self.slots.iter_mut().filter(|slot| slot.number > completed) {
            std::mem::forget(slot.buffer.take());
        }
    }
}
