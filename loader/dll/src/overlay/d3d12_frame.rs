use std::mem::ManuallyDrop;
use std::sync::Arc;

use amml_abi::{AmmlD3d12Surface, AmmlStatus};
use windows::Win32::Graphics::Direct3D12::{
    D3D12_CPU_DESCRIPTOR_HANDLE, D3D12_HEAP_PROPERTIES, D3D12_HEAP_TYPE_DEFAULT, D3D12_RESOURCE_BARRIER,
    D3D12_RESOURCE_BARRIER_0, D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES, D3D12_RESOURCE_BARRIER_TYPE_TRANSITION,
    D3D12_RESOURCE_DESC, D3D12_RESOURCE_DIMENSION_TEXTURE2D, D3D12_RESOURCE_STATE_COPY_SOURCE,
    D3D12_RESOURCE_STATE_RENDER_TARGET, D3D12_RESOURCE_STATES, D3D12_RESOURCE_TRANSITION_BARRIER, ID3D12Device,
    ID3D12GraphicsCommandList, ID3D12Resource,
};
use windows::core::Interface;

use super::{BackBufferCopy, GpuProgress};

/// One open command list with its back buffer, which is in the `RENDER_TARGET` state. `FrameRing::submit` sends it;
/// dropped in any other way, also by a panic that unwinds, the list is closed and nothing reaches the queue.
pub struct D3d12Frame {
    device: ID3D12Device,
    list: ID3D12GraphicsCommandList,
    target: D3D12_CPU_DESCRIPTOR_HANDLE,
    // Released by `finish` or `abandon`, before the waiters are told that the frame is over.
    back_buffer: ManuallyDrop<ID3D12Resource>,
    width: u32,
    height: u32,
    format: u32,
    samples: u32,
    number: u64,
    slot: usize,
    progress: Arc<GpuProgress>,
    // False once the progress was told how the frame ended.
    open: bool,
}

impl D3d12Frame {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        device: ID3D12Device,
        list: ID3D12GraphicsCommandList,
        target: D3D12_CPU_DESCRIPTOR_HANDLE,
        back_buffer: ID3D12Resource,
        desc: &D3D12_RESOURCE_DESC,
        number: u64,
        slot: usize,
        progress: Arc<GpuProgress>,
    ) -> Self {
        Self {
            device,
            list,
            target,
            back_buffer: ManuallyDrop::new(back_buffer),
            width: desc.Width as u32,
            height: desc.Height,
            format: desc.Format.0 as u32,
            samples: desc.SampleDesc.Count,
            number,
            slot,
            progress,
            open: true,
        }
    }

    /// The number this frame gets when it is submitted.
    pub fn number(&self) -> u64 {
        self.number
    }

    pub fn list(&self) -> &ID3D12GraphicsCommandList {
        &self.list
    }

    /// The render target view of the back buffer.
    pub fn target(&self) -> D3D12_CPU_DESCRIPTOR_HANDLE {
        self.target
    }

    pub fn back_buffer(&self) -> &ID3D12Resource {
        &self.back_buffer
    }

    /// The frame as a listener gets it, with device epoch `epoch`. The pointers are borrowed from this value.
    pub fn surface(&self, epoch: u64) -> AmmlD3d12Surface {
        AmmlD3d12Surface {
            size: AmmlD3d12Surface::SIZE_V1,
            version: 1,
            width: self.width,
            height: self.height,
            format: self.format,
            _reserved: 0,
            device_epoch: epoch,
            device: self.device.as_raw(),
            list: self.list.as_raw(),
            target: self.target.ptr,
            frame: self.number,
            completed: self.progress.completed(),
        }
    }

    /// Records a copy of the back buffer, as drawn so far, into `dest`, which is in the `COPY_DEST` state.
    /// `INVALID_ARGUMENT` for a `dest` that is not a 2D texture. `REFUSED` for the back buffer itself, a texture of
    /// another device, of another size, of a format other than the back buffer's (or its sRGB or UNORM twin), of
    /// another sample count, with several mips or array slices, or outside the default heap.
    pub fn copy_to(&self, dest: &ID3D12Resource) -> Result<(), AmmlStatus> {
        self.check(dest)?;
        Self::record_transition(
            &self.list,
            &self.back_buffer,
            D3D12_RESOURCE_STATE_RENDER_TARGET,
            D3D12_RESOURCE_STATE_COPY_SOURCE,
        );
        // SAFETY: the list is open; both resources are of one device with the same size, format family and sample
        // count, one mip and one slice.
        unsafe { self.list.CopyResource(dest, self.back_buffer()) };
        Self::record_transition(
            &self.list,
            &self.back_buffer,
            D3D12_RESOURCE_STATE_COPY_SOURCE,
            D3D12_RESOURCE_STATE_RENDER_TARGET,
        );
        Ok(())
    }

    pub(crate) fn record_transition(
        list: &ID3D12GraphicsCommandList,
        resource: &ID3D12Resource,
        before: D3D12_RESOURCE_STATES,
        after: D3D12_RESOURCE_STATES,
    ) {
        let barrier = D3D12_RESOURCE_BARRIER {
            Type: D3D12_RESOURCE_BARRIER_TYPE_TRANSITION,
            Anonymous: D3D12_RESOURCE_BARRIER_0 {
                Transition: ManuallyDrop::new(D3D12_RESOURCE_TRANSITION_BARRIER {
                    // SAFETY: the pointer is borrowed for the call below and never released through this copy.
                    pResource: unsafe { std::mem::transmute_copy(resource) },
                    Subresource: D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES,
                    StateBefore: before,
                    StateAfter: after,
                }),
            },
            ..Default::default()
        };
        // SAFETY: the list is open and the resource is live.
        unsafe { list.ResourceBarrier(&[barrier]) };
    }

    pub(crate) fn slot(&self) -> usize {
        self.slot
    }

    // The list was sent to the queue as frame `number`. The frame must not be used after this.
    pub(crate) fn finish(&mut self, number: u64) {
        self.end(Some(number));
    }

    // The list is closed already, or failed to close. The frame must not be used after this.
    pub(crate) fn abandon(&mut self) {
        self.end(None);
    }

    fn end(&mut self, submitted: Option<u64>) {
        if !self.open {
            return;
        }
        self.open = false;
        // SAFETY: `open` lets this run once, and no caller uses the frame afterwards.
        unsafe { ManuallyDrop::drop(&mut self.back_buffer) };
        self.progress.frame_closed(submitted);
    }

    fn check(&self, dest: &ID3D12Resource) -> Result<(), AmmlStatus> {
        // SAFETY: the resource is live.
        let desc = unsafe { dest.GetDesc() };
        if desc.Dimension != D3D12_RESOURCE_DIMENSION_TEXTURE2D {
            return Err(AmmlStatus::INVALID_ARGUMENT);
        }
        if BackBufferCopy::identity(dest) == BackBufferCopy::identity(self.back_buffer()) {
            return Err(AmmlStatus::REFUSED);
        }
        let mut device: Option<ID3D12Device> = None;
        // SAFETY: the resource is live and the out pointer is a local.
        let found = unsafe { dest.GetDevice(&mut device) };
        let same_device = found.is_ok()
            && device.is_some_and(|device| BackBufferCopy::identity(&device) == BackBufferCopy::identity(&self.device));
        let mut heap = D3D12_HEAP_PROPERTIES::default();
        // SAFETY: the resource is live and `heap` is writable for the call; a reserved resource has no heap.
        let in_default_heap =
            unsafe { dest.GetHeapProperties(Some(&mut heap), None) }.is_ok() && heap.Type == D3D12_HEAP_TYPE_DEFAULT;
        let fits = same_device
            && in_default_heap
            && desc.Width == u64::from(self.width)
            && desc.Height == self.height
            && BackBufferCopy::same_family(desc.Format.0 as u32, self.format)
            && desc.SampleDesc.Count == self.samples
            && desc.MipLevels == 1
            && desc.DepthOrArraySize == 1;
        if fits { Ok(()) } else { Err(AmmlStatus::REFUSED) }
    }
}

impl Drop for D3d12Frame {
    fn drop(&mut self) {
        if self.open {
            // SAFETY: the list is open. It is not submitted, so a failure to close needs no handling.
            let _ = unsafe { self.list.Close() };
            self.abandon();
        }
    }
}
