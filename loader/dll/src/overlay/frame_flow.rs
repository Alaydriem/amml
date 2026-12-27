use std::sync::Arc;

use amml_abi::{AmmlDrawSurface, AmmlSize, AmmlSurfaceLoss};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Direct3D11::ID3D11Device;
use windows::Win32::Graphics::Direct3D12::ID3D12Device;
use windows::Win32::Graphics::Dxgi::{
    DXGI_ERROR_DEVICE_REMOVED, DXGI_ERROR_DEVICE_RESET, DXGI_SWAP_CHAIN_DESC, IDXGISwapChain,
};
use windows::Win32::UI::WindowsAndMessaging::{GetClientRect, InternalGetWindowText, IsWindow};
use windows::core::{HRESULT, IUnknown, Interface};

use super::{
    CaptureJob, CaptureRead, ChainTargets, D3d12Device, D3d12Frame, DrawSurface, DropCount, FrameCapture, GpuProgress,
    OldListenerNote, OverlayDevice, OverlayPath, QueueSlot, SurfaceEnd,
};
use crate::{LoaderState, WindowService};

/// The render side of the overlay: which chain and window it is bound to, the device listeners draw with, and the
/// decisions of one Present or ResizeBuffers. Lives in `OverlayShared` behind its lock, which no event raise holds.
///
/// Binding: nothing is bound before the game gate opens. The first outermost Present after that binds its chain,
/// and its window is attached to the loader's window service. A chain on another window is ignored while the bound
/// window exists; once it is gone, the next chain presented is bound. A new chain or a new device on the bound
/// window ends the surface and binds again. A chain whose device is removed (`GetDeviceRemovedReason` is not `S_OK`)
/// is not bound; liveness is asked of the device itself, so a new device at the freed address of a removed one binds.
///
/// Device: the path is that of the bound chain's device. A D3D11 chain is drawn with an `OverlayDevice`, a D3D12 chain
/// with a `D3d12Device`. Made at the first frame that has a `FramePresent` listener, and kept until the surface ends.
/// Each device has the next `device_epoch` (from 1); a device after the first is announced with
/// `RenderDeviceReset`. While it lives, its address cannot be taken by a new device, so the identity compare by address
/// stays sound. A frame with a capture to copy (or a copy in flight) also makes the device.
///
/// Dropped frames: a D3D12 list that is not submitted also loses what listeners recorded in it, so the next present of
/// the bound chain ends the surface (`SurfaceEnd::FrameDropped`). The chain, the window and the queue stay. The drop
/// that spends `DropCount::LIMIT` ends it as `SurfaceEnd::LastDrop` instead, which also lets go of the queue.
///
/// Captures: the staging textures of the back-buffer copies (`FrameCapture`) are made on the device and go with it,
/// so a surface loss, a lost device and the shutdown drop them; the jobs of the copies then in flight wait in
/// `take_dropped` for the caller to fail them. The read-back buffers of a D3D12 chain are in its `D3d12Device`; the
/// copies it had finished when it went wait in `take_reads`.
#[derive(Default)]
pub struct FrameFlow {
    targets: ChainTargets,
    device: Option<OverlayDevice>,
    d3d12: Option<D3d12Device>,
    old_listeners: OldListenerNote,
    drops: DropCount,
    // The copies found finished when a device went, for `take_reads`.
    reads: Vec<CaptureRead>,
    // No device can be made on the bound chain; tried again after the next bind.
    device_failed: bool,
    // The epoch of `device`; 0 while there is none.
    epoch: u64,
    // The last epoch given.
    last_epoch: u64,
    // The epoch a dropped frame ended, while mods still hold what they made on its device; 0 otherwise.
    dropped_epoch: u64,
    // A device made after the first, to be announced with `RenderDeviceReset`.
    reset: Option<u64>,
    queue_wait_logged: bool,
    // A failure to make the frame's targets was logged since the last bind or resize.
    target_warned: bool,
    // The window drawn on, as its handle value; 0 when none is bound.
    bound_window: usize,
    // Identity only: the device of the bound chain (its `IUnknown`); 0 when none is bound.
    bound_device: usize,
    // Identity only: the D3D12 device of the bound chain; 0 for a D3D11 chain. DXGI gives a D3D12 chain's device,
    // not its queue, from `GetDevice`.
    chain_d3d12: usize,
    queue_logged: bool,
    capture: FrameCapture,
    // The jobs of copies dropped with the device, for `take_dropped`.
    dropped: Vec<CaptureJob>,
}

impl FrameFlow {
    // The longest window title the bind log line carries, in UTF-16 units.
    const TITLE_UNITS: usize = 128;

    pub const fn new() -> Self {
        Self {
            targets: ChainTargets::new(),
            device: None,
            d3d12: None,
            old_listeners: OldListenerNote::new(),
            drops: DropCount::new(),
            reads: Vec::new(),
            device_failed: false,
            epoch: 0,
            last_epoch: 0,
            dropped_epoch: 0,
            reset: None,
            queue_wait_logged: false,
            target_warned: false,
            bound_window: 0,
            bound_device: 0,
            chain_d3d12: 0,
            queue_logged: false,
            capture: FrameCapture::new(),
            dropped: Vec::new(),
        }
    }

    /// The path of the bound chain, by the kind of its device.
    pub fn path(&self) -> OverlayPath {
        if self.chain_d3d12 == 0 { OverlayPath::D3d11 } else { OverlayPath::D3d12 }
    }

    /// What ends the surface at this outermost Present of `chain`, if anything. Nothing is dropped here: the caller
    /// raises `SurfaceLost` first, then calls `end_surface`.
    pub fn loss(&self, chain: &IDXGISwapChain) -> Option<SurfaceEnd> {
        if self.drops.is_last() {
            return Some(SurfaceEnd::LastDrop);
        }
        if self.bound_window != 0 && !Self::is_window(self.bound_window) {
            return Some(SurfaceEnd::WindowGone);
        }
        if self.targets.is_chain(chain) {
            if Self::device_of(chain) != self.bound_device {
                return Some(SurfaceEnd::NewDevice);
            }
            return self.drops.is_pending().then_some(SurfaceEnd::FrameDropped);
        }
        if !self.targets.is_bound() {
            return None;
        }
        // SAFETY: DXGI calls Present with a live swap chain for the call.
        let desc = unsafe { chain.GetDesc() }.ok()?;
        if desc.OutputWindow.0.expose_provenance() != self.bound_window {
            return None;
        }
        let device = Self::device_of(chain);
        if device == 0 || Self::is_removed(chain) {
            return None;
        }
        Some(SurfaceEnd::NewChain { device_changed: device != self.bound_device })
    }

    /// Ends the surface for `end`, after `SurfaceLost` was raised: every back buffer reference and the device go.
    pub fn end_surface(&mut self, queue: &QueueSlot, end: SurfaceEnd) {
        match end {
            SurfaceEnd::WindowGone => {
                curia::info!("overlay window is gone, the next swap chain is bound", { hwnd: self.bound_window });
                self.lose_surface(queue, end.reason());
                self.unbind();
            }
            SurfaceEnd::NewDevice => {
                curia::info!("overlay sees a new device on the bound swap chain");
                self.lose_surface(queue, end.reason());
                self.targets.forget();
            }
            SurfaceEnd::NewChain { device_changed } => {
                curia::info!("overlay sees a new swap chain on the bound window", { new_device: device_changed });
                self.lose_surface(queue, end.reason());
                self.targets.forget();
            }
            SurfaceEnd::FrameDropped => {
                curia::warn!("overlay dropped a frame, the surface is made again", { device_epoch: self.epoch });
                self.dropped_epoch = self.epoch;
                self.drop_device();
            }
            SurfaceEnd::LastDrop => {
                curia::warn!("overlay dropped its last frame and lets go of the game's device", {
                    device_epoch: self.epoch
                });
                self.lose_surface(queue, end.reason());
                self.targets.forget();
                self.bound_device = 0;
            }
        }
    }

    /// The epoch `SurfaceLost` carries for `reason`; 0 when no mod holds anything to release. While there is no device,
    /// a changed device still ends what mods kept over a dropped frame, and that epoch is given once.
    pub fn lost_epoch(&mut self, reason: AmmlSurfaceLoss) -> u64 {
        if self.epoch == 0 && reason == AmmlSurfaceLoss::DEVICE_CHANGED {
            return std::mem::take(&mut self.dropped_epoch);
        }
        self.epoch
    }

    /// True when no device could be made after a dropped frame, so what mods kept over it will not be drawn with.
    pub fn start_failed_after_drop(&self) -> bool {
        self.device_failed && self.dropped_epoch != 0
    }

    /// True once the session had `DropCount::LIMIT` dropped frames and the last surface of them has ended.
    pub fn drops_spent(&self) -> bool {
        self.drops.is_spent()
    }

    /// The GPU progress of the D3D12 device; `None` without one.
    pub fn progress(&self) -> Option<Arc<GpuProgress>> {
        self.d3d12.as_ref().map(D3d12Device::progress)
    }

    /// The outermost Present of `chain`, not a test Present, after any loss was ended: binds the chain when it may.
    /// True when it is the bound chain, so the present is a frame.
    pub fn present(&mut self, state: &LoaderState, queue: &QueueSlot, chain: &IDXGISwapChain) -> bool {
        if self.targets.is_chain(chain) {
            self.note_queue(queue);
            return true;
        }
        if self.bound_window == 0 && !state.events().gate().is_open() {
            return false;
        }
        // SAFETY: DXGI calls Present with a live swap chain for the call.
        let Ok(desc) = (unsafe { chain.GetDesc() }) else {
            return false;
        };
        let window = desc.OutputWindow.0.expose_provenance();
        if self.bound_window != 0 && window != self.bound_window {
            return false;
        }
        let device = Self::device_of(chain);
        if device == 0 || Self::is_removed(chain) {
            return false;
        }
        if self.targets.is_bound() {
            // `loss` did not see this chain (its `GetDesc` failed then); it ends the surface at the next present.
            return false;
        }
        self.bind(state, chain, &desc, window, device);
        true
    }

    /// The epoch of the device listeners draw with; 0 while there is none.
    pub fn epoch(&self) -> u64 {
        self.epoch
    }

    /// True when `result`, of a present of the bound chain, says its device is removed or reset.
    pub fn is_lost_result(&self, result: HRESULT) -> bool {
        (result == DXGI_ERROR_DEVICE_REMOVED || result == DXGI_ERROR_DEVICE_RESET) && self.targets.is_bound()
    }

    /// After a present that gave `result` (device removed or reset) and the `SurfaceLost` it raised: ends the surface
    /// and unbinds the chain. The window stays, and the next chain on it with a new device is bound.
    pub fn device_lost(&mut self, queue: &QueueSlot, result: HRESULT) {
        curia::warn!("overlay device lost", { result: format!("{:#x}", result.0) });
        self.lose_surface(queue, AmmlSurfaceLoss::DEVICE_CHANGED);
        self.bound_device = 0;
        self.targets.forget();
    }

    /// Makes the device listeners draw with when there is none (after a bind or a loss). True when a device exists.
    /// A device after the first is kept for `take_reset`, which the caller raises before the frame's targets exist.
    pub fn ensure_device(&mut self, queue: &QueueSlot, chain: &IDXGISwapChain) -> bool {
        match self.path() {
            OverlayPath::D3d11 => self.device.is_some() || self.start_device(chain),
            OverlayPath::D3d12 => self.d3d12.is_some() || self.start_d3d12(queue, chain),
        }
    }

    /// The surface a listener of a D3D12 frame gets in the event: the size, format and device epoch, `wrapped` 1 and
    /// no pointer. `None` without a D3D12 device, while a side of the buffer is 0, and while the window's client area
    /// is empty (a minimised window keeps small buffers that nothing shows).
    pub fn d3d12_surface(&self) -> Option<AmmlDrawSurface> {
        let (width, height) = self.targets.size();
        if self.d3d12.is_none() || width == 0 || height == 0 || Self::is_empty_window(self.bound_window) {
            return None;
        }
        Some(AmmlDrawSurface {
            width,
            height,
            format: self.targets.format(),
            wrapped: 1,
            device_epoch: self.epoch,
            ..DrawSurface::empty()
        })
    }

    /// The open list of this present's back buffer, when the ring gives one.
    pub fn open_frame(&mut self, chain: &IDXGISwapChain) -> Option<D3d12Frame> {
        self.d3d12.as_mut()?.open_frame(chain)
    }

    /// Sends `frame` to the queue, or drops it when `drop` is set. A frame that is dropped, or cannot be sent, counts
    /// as a dropped frame, and the jobs of its copies are kept for `take_dropped`.
    pub fn end_frame(&mut self, frame: D3d12Frame, drop: bool) {
        let Some(device) = &mut self.d3d12 else {
            return;
        };
        let sent = if drop { Err(device.discard(frame)) } else { device.submit(frame) };
        if let Err(failed) = sent {
            self.drops.note();
            self.dropped.extend(failed);
        }
    }

    /// Drops `frame` because a mod is disabled on the thread that draws it. The surface ends as after any dropped
    /// frame, but the frame does not count toward the limit.
    pub fn drop_for_disable(&mut self, frame: D3d12Frame) {
        let Some(device) = &mut self.d3d12 else {
            return;
        };
        self.dropped.extend(device.discard(frame));
        self.drops.note_uncounted();
    }

    /// The jobs of every D3D12 copy not handed out yet, for a GPU that does not finish: they will not be read. A buffer
    /// the GPU may still write is kept.
    pub fn take_unfinished_copies(&mut self) -> Vec<CaptureJob> {
        let mut jobs = self.take_dropped();
        if let Some(device) = &mut self.d3d12 {
            jobs.extend(device.release_copies());
        }
        jobs
    }

    /// Records a copy of the back buffer of `frame` for `jobs`; gives back the jobs when no copy was recorded.
    pub fn record_capture(&mut self, frame: &D3d12Frame, jobs: Vec<CaptureJob>) -> Vec<CaptureJob> {
        match &mut self.d3d12 {
            Some(device) => device.record(frame, jobs),
            None => jobs,
        }
    }

    /// True when a D3D12 read-back buffer can take a copy now.
    pub fn has_free_capture(&mut self) -> bool {
        self.d3d12.as_mut().is_some_and(D3d12Device::has_free_capture)
    }

    /// True the first time since the bind for the mod at `owner`.
    pub fn note_old_listener(&mut self, owner: usize) -> bool {
        self.old_listeners.note(owner)
    }

    /// The draw surface of this frame of the bound `chain`, with a reference of its own to each object, made after
    /// `ensure_device`. `None` without a device, when no target can be made, and while a side of the buffer is 0. A
    /// buffer size or format other than the kept one is given to the window service.
    pub fn surface(&mut self, state: &LoaderState, chain: &IDXGISwapChain) -> Option<DrawSurface> {
        let device = self.device.as_ref()?;
        let (back_buffer, desc, target) = match ChainTargets::native(&device.device, chain) {
            Ok(made) => made,
            Err(error) => {
                Self::warn_target(&mut self.target_warned, &error);
                return None;
            }
        };
        let format = desc.Format.0 as u32;
        if self.targets.note_buffer(desc.Width, desc.Height, format, desc.SampleDesc.Count) {
            state.window().set_buffer(AmmlSize { width: desc.Width, height: desc.Height });
        }
        if desc.Width == 0 || desc.Height == 0 {
            return None;
        }
        Some(DrawSurface {
            device: device.device.clone(),
            context: device.context.clone(),
            target,
            back_buffer,
            width: desc.Width,
            height: desc.Height,
            format,
            samples: desc.SampleDesc.Count,
            epoch: self.epoch,
        })
    }

    /// The surface listeners that take it on demand get before one asks: the device, the kept size and format, and no
    /// context, target or back buffer. `None` without a device and while a side of the buffer is 0. The
    /// buffer's description is read (no view is made), and a size or format other than the kept one is given to
    /// the window service, as `surface` does.
    pub fn waiting_surface(&mut self, state: &LoaderState, chain: &IDXGISwapChain) -> Option<AmmlDrawSurface> {
        self.device.as_ref()?;
        match ChainTargets::native_desc(chain) {
            Ok(desc) => {
                let format = desc.Format.0 as u32;
                if self.targets.note_buffer(desc.Width, desc.Height, format, desc.SampleDesc.Count) {
                    state.window().set_buffer(AmmlSize { width: desc.Width, height: desc.Height });
                }
            }
            Err(error) => {
                Self::warn_target(&mut self.target_warned, &error);
                return None;
            }
        }
        let device = self.device.as_ref()?;
        let (width, height) = self.targets.size();
        if width == 0 || height == 0 {
            return None;
        }
        let format = self.targets.format();
        Some(DrawSurface::waiting(&device.device, width, height, format, self.epoch))
    }

    /// The epoch of a device made after the first, once, for `RenderDeviceReset`.
    pub fn take_reset(&mut self) -> Option<u64> {
        self.reset.take()
    }

    /// True when `chain` is the bound chain.
    pub fn is_bound_chain(&self, chain: &IDXGISwapChain) -> bool {
        self.targets.is_chain(chain)
    }

    /// After `ResizeBuffers` of the bound chain, whether it succeeded: the size the chain has now (its arguments may
    /// be 0, and a failure keeps the old buffers), given to the window service.
    pub fn after_resize(&mut self, state: &LoaderState, chain: &IDXGISwapChain) -> AmmlSize {
        // SAFETY: the chain is live for the ResizeBuffers that called this.
        if let Ok(desc) = unsafe { chain.GetDesc() } {
            self.targets.set_desc(&desc);
        }
        self.target_warned = false;
        let (width, height) = self.targets.size();
        let size = AmmlSize { width, height };
        state.window().set_buffer(size);
        size
    }

    /// Drops every back buffer reference and the device while the loader shuts down or after a panic, on the render
    /// thread; nothing is made again.
    pub fn close(&mut self) {
        self.drop_device();
    }

    pub fn targets(&self) -> &ChainTargets {
        &self.targets
    }

    /// Copies the back buffer of `surface` into a staging texture for `jobs`; gives back the jobs when no copy was
    /// made.
    pub fn copy(&mut self, surface: &DrawSurface, jobs: Vec<CaptureJob>) -> Vec<CaptureJob> {
        match self.capture.request(&surface.device, &surface.context, &surface.back_buffer, jobs) {
            Ok(()) => Vec::new(),
            Err(jobs) => jobs,
        }
    }

    /// Reads the copies in flight that are ready, with no wait; each read or failed copy is given once. Once per
    /// present: on the D3D12 path a call counts as a present a copy has waited.
    pub fn poll_captures(&mut self) -> Vec<CaptureRead> {
        if let Some(device) = &mut self.d3d12 {
            return device.poll();
        }
        match &self.device {
            Some(device) if self.capture.in_flight() => self.capture.poll(&device.context),
            _ => Vec::new(),
        }
    }

    /// True while a copy waits to be read.
    pub fn capture_in_flight(&self) -> bool {
        self.capture.in_flight()
    }

    /// The jobs of the copies dropped with the device since the last call.
    pub fn take_dropped(&mut self) -> Vec<CaptureJob> {
        std::mem::take(&mut self.dropped)
    }

    /// The copies found finished when a device went, since the last call.
    pub fn take_reads(&mut self) -> Vec<CaptureRead> {
        std::mem::take(&mut self.reads)
    }

    fn start_d3d12(&mut self, queue: &QueueSlot, chain: &IDXGISwapChain) -> bool {
        if self.device_failed {
            return false;
        }
        match D3d12Device::start(chain, queue) {
            Ok(Some(device)) => {
                self.next_epoch("D3D12");
                self.d3d12 = Some(device);
                true
            }
            Ok(None) => {
                self.warn_queue_wait();
                false
            }
            Err(error) => {
                curia::error!("overlay could not make its D3D12 objects", {
                    result: format!("{:#x}", error.code().0)
                });
                self.device_failed = true;
                false
            }
        }
    }

    fn next_epoch(&mut self, path: &'static str) {
        self.last_epoch += 1;
        self.epoch = self.last_epoch;
        self.dropped_epoch = 0;
        if self.epoch > 1 {
            self.reset = Some(self.epoch);
        }
        curia::info!("overlay device ready", { path: path, device_epoch: self.epoch });
    }

    fn warn_queue_wait(&mut self) {
        if !self.queue_wait_logged {
            self.queue_wait_logged = true;
            curia::info!("overlay is waiting for the command queue, frames have no surface until then");
        }
    }

    fn start_device(&mut self, chain: &IDXGISwapChain) -> bool {
        if self.device_failed {
            return false;
        }
        let Some(device) = OverlayDevice::start(chain) else {
            self.device_failed = true;
            return false;
        };
        self.next_epoch("D3D11");
        self.device = Some(device);
        true
    }

    fn warn_target(warned: &mut bool, error: &windows::core::Error) {
        if !*warned {
            *warned = true;
            curia::warn!("overlay could not make the targets of the game's swap chain", {
                result: format!("{:#x}", error.code().0)
            });
        }
    }

    fn bind(
        &mut self,
        state: &LoaderState,
        chain: &IDXGISwapChain,
        desc: &DXGI_SWAP_CHAIN_DESC,
        window: usize,
        device: usize,
    ) {
        self.targets.bind(chain, desc);
        self.bound_window = window;
        self.bound_device = device;
        self.device_failed = false;
        self.target_warned = false;
        self.old_listeners.clear();
        self.chain_d3d12 = Self::d3d12_of(chain);
        self.queue_logged = false;
        let (width, height) = self.targets.size();
        state.window().set_buffer(AmmlSize { width, height });
        state.window().attach(window);
        curia::info!("overlay bound", {
            hwnd: window,
            title: Self::title(window),
            width: width,
            height: height,
            format: self.targets.format(),
            buffers: desc.BufferCount,
            d3d12: self.chain_d3d12 != 0
        });
    }

    // Where the surface of the bound chain ends: the device and the kept queue go. A new chain, also on the same
    // device, may present on a new queue; drawing through the old one removed the device in a test.
    fn lose_surface(&mut self, queue: &QueueSlot, reason: AmmlSurfaceLoss) {
        curia::info!("overlay surface lost", { reason: reason.0, device_epoch: self.epoch });
        self.drop_device();
        queue.clear();
        self.chain_d3d12 = 0;
        self.queue_logged = false;
    }

    // The staging textures go before the devices.
    fn drop_device(&mut self) {
        self.drops.surface_ended();
        let dropped = self.capture.release();
        self.dropped.extend(dropped);
        if let Some(device) = self.d3d12.take() {
            let (reads, jobs) = device.close();
            self.reads.extend(reads);
            self.dropped.extend(jobs);
        }
        self.device = None;
        self.epoch = 0;
        self.device_failed = false;
        self.queue_wait_logged = false;
        self.target_warned = false;
    }

    fn unbind(&mut self) {
        self.targets.forget();
        self.bound_window = 0;
        self.bound_device = 0;
        self.chain_d3d12 = 0;
        self.queue_logged = false;
    }

    // Once per bind of a D3D12 chain: whether the queue kept from `ExecuteCommandLists` belongs to the chain's
    // device. DXGI does not give the chain's own queue, so this is the closest check the loader can make.
    fn note_queue(&mut self, queue: &QueueSlot) {
        if self.queue_logged || self.chain_d3d12 == 0 {
            return;
        }
        let Some(kept) = queue.get() else {
            return;
        };
        self.queue_logged = true;
        let mut kept_device: Option<ID3D12Device> = None;
        // SAFETY: the kept queue is live and the out pointer is a writable local.
        let kept_device = unsafe { kept.GetDevice(&mut kept_device) }.ok().and(kept_device);
        let kept_device = kept_device.map_or(0, |device| device.as_raw().expose_provenance());
        curia::info!("overlay queue", {
            kept: format!("{:#x}", kept.as_raw().expose_provenance()),
            chain_device: format!("{:#x}", self.chain_d3d12),
            same_device: kept_device == self.chain_d3d12
        });
    }

    // Identity only: the reference taken here is released on return; 0 when the chain gives no device.
    fn device_of(chain: &IDXGISwapChain) -> usize {
        // SAFETY: the chain is live for the call that called this.
        unsafe { chain.GetDevice::<IUnknown>() }.map_or(0, |device| device.as_raw().expose_provenance())
    }

    // Identity only: the D3D12 device of a D3D12 chain; 0 for a D3D11 chain.
    fn d3d12_of(chain: &IDXGISwapChain) -> usize {
        // SAFETY: as for `device_of`.
        unsafe { chain.GetDevice::<ID3D12Device>() }.map_or(0, |device| device.as_raw().expose_provenance())
    }

    // True when the device of `chain` reports itself removed: `GetDeviceRemovedReason` is not `S_OK`. A chain with
    // neither a D3D11 nor a D3D12 device counts as not removed; it fails later, when its device is made.
    fn is_removed(chain: &IDXGISwapChain) -> bool {
        // SAFETY: the chain is live for the call that called this.
        if let Ok(device) = unsafe { chain.GetDevice::<ID3D11Device>() } {
            // SAFETY: the device is live.
            return unsafe { device.GetDeviceRemovedReason() }.is_err();
        }
        // SAFETY: as above.
        if let Ok(device) = unsafe { chain.GetDevice::<ID3D12Device>() } {
            // SAFETY: the device is live.
            return unsafe { device.GetDeviceRemovedReason() }.is_err();
        }
        false
    }

    fn is_window(hwnd: usize) -> bool {
        // SAFETY: a handle that is not a window gives false.
        unsafe { IsWindow(Some(WindowService::handle(hwnd))) }.as_bool()
    }

    // False when the client area cannot be read.
    fn is_empty_window(hwnd: usize) -> bool {
        let mut area = RECT::default();
        // SAFETY: `area` is a writable local; a handle that is not a window fails. The call sends no message.
        let read = unsafe { GetClientRect(WindowService::handle(hwnd), &mut area) };
        read.is_ok() && (area.right <= area.left || area.bottom <= area.top)
    }

    fn title(hwnd: usize) -> String {
        let mut text = [0u16; Self::TITLE_UNITS];
        let window: HWND = WindowService::handle(hwnd);
        // SAFETY: `text` is a writable local; a handle that is not a window gives 0. The call sends no message, so the
        // render thread never waits for the window thread.
        let length = unsafe { InternalGetWindowText(window, &mut text) };
        let length = usize::try_from(length).unwrap_or(0).min(text.len());
        String::from_utf16_lossy(&text[..length])
    }
}
