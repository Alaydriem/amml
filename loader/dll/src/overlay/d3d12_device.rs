use std::sync::Arc;

use windows::Win32::Graphics::Direct3D12::ID3D12Device;
use windows::Win32::Graphics::Dxgi::IDXGISwapChain;

use super::{CaptureJob, CaptureRead, D3d12Capture, D3d12Frame, FrameRing, GpuProgress, OpenError, QueueSlot};

/// What the loader keeps to draw a D3D12 chain: its device, the frame ring on the kept DIRECT queue, and the capture
/// buffers. Render thread only; it lives until the surface of its epoch is lost. An open frame of it is dropped
/// before it is.
pub struct D3d12Device {
    device: ID3D12Device,
    progress: Arc<GpuProgress>,
    capture: D3d12Capture,
    ring: FrameRing,
    full_logged: bool,
    failure_logged: bool,
}

impl D3d12Device {
    /// For `chain`, on the queue `queue` holds, which must belong to the chain's device. `None` while there is no
    /// such queue; a queue of another device is dropped from the slot.
    pub fn start(chain: &IDXGISwapChain, slot: &QueueSlot) -> windows::core::Result<Option<Self>> {
        let Some(queue) = slot.get() else {
            return Ok(None);
        };
        // SAFETY: the chain is live for the Present that called this.
        let device: ID3D12Device = unsafe { chain.GetDevice() }?;
        let mut queue_device: Option<ID3D12Device> = None;
        // SAFETY: the queue is live and the out pointer is a writable local.
        let queue_device = unsafe { queue.GetDevice(&mut queue_device) }.ok().and(queue_device);
        if queue_device.as_ref() != Some(&device) {
            curia::info!("overlay drops a kept queue of another device");
            slot.clear();
            return Ok(None);
        }
        let progress = Arc::new(GpuProgress::new());
        let ring = FrameRing::new(&device, &queue, progress.clone())?;
        Ok(Some(Self {
            device,
            progress,
            capture: D3d12Capture::new(),
            ring,
            full_logged: false,
            failure_logged: false,
        }))
    }

    /// The open list of this present's back buffer. `None` when every slot is busy or the list cannot be opened;
    /// each is logged once.
    pub fn open_frame(&mut self, chain: &IDXGISwapChain) -> Option<D3d12Frame> {
        match self.ring.open(chain) {
            Ok(frame) => Some(frame),
            Err(OpenError::Full) => {
                if !self.full_logged {
                    self.full_logged = true;
                    curia::warn!("overlay frame slots are all busy, the frame has no surface", {
                        slots: FrameRing::SLOTS
                    });
                }
                None
            }
            Err(OpenError::Failed(error)) => {
                self.warn_failure(&error);
                None
            }
        }
    }

    /// Sends `frame` to the queue. `Err` when that fails, with the jobs of the copies recorded in it.
    pub fn submit(&mut self, frame: D3d12Frame) -> Result<(), Vec<CaptureJob>> {
        let number = frame.number();
        match self.ring.submit(frame) {
            Ok(_) => Ok(()),
            Err(error) => {
                self.warn_failure(&error);
                // The list reached the queue when only the signal after it failed.
                let sent = self.progress.last_submitted() == number;
                Err(self.capture.abandon(number, sent))
            }
        }
    }

    /// Drops `frame`, so nothing of it reaches the queue. The next frame takes its number, so the copies recorded in
    /// it are forgotten now; gives their jobs.
    pub fn discard(&mut self, frame: D3d12Frame) -> Vec<CaptureJob> {
        let number = frame.number();
        self.ring.discard(frame);
        self.capture.abandon(number, false)
    }

    /// What the GPU was given and has finished, for a wait with no lock on this device.
    pub fn progress(&self) -> Arc<GpuProgress> {
        self.progress.clone()
    }

    /// Records a copy of the back buffer of `frame` for `jobs`; gives back the jobs when no copy was recorded.
    pub fn record(&mut self, frame: &D3d12Frame, jobs: Vec<CaptureJob>) -> Vec<CaptureJob> {
        self.capture.request(&self.device, frame, jobs).err().unwrap_or_default()
    }

    /// True when a read-back buffer can take a copy now. The first time none can is logged.
    pub fn has_free_capture(&mut self) -> bool {
        let free = self.capture.has_free();
        if !free {
            self.capture.note_full();
        }
        free
    }

    /// The copies the GPU has finished, and those that failed. Once per present.
    pub fn poll(&mut self) -> Vec<CaptureRead> {
        self.capture.poll(self.progress.completed())
    }

    /// Gives the jobs of every copy not handed out yet, which will not be read; a buffer the GPU may still write is
    /// kept.
    pub fn release_copies(&mut self) -> Vec<CaptureJob> {
        self.capture.release()
    }

    /// Ends the device: gives the finished copies, and the jobs of those the GPU has not finished. A buffer or list
    /// the GPU may still use is not released.
    pub fn close(mut self) -> (Vec<CaptureRead>, Vec<CaptureJob>) {
        let reads = self.poll();
        let jobs = self.capture.release();
        (reads, jobs)
    }

    fn warn_failure(&mut self, error: &windows::core::Error) {
        if !self.failure_logged {
            self.failure_logged = true;
            curia::warn!("overlay could not record or send a D3D12 frame", {
                result: format!("{:#x}", error.code().0)
            });
        }
    }
}
