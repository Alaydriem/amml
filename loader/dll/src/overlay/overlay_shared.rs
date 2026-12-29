use std::ffi::c_void;
use std::panic::AssertUnwindSafe;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use amml_abi::{
    AmmlBand, AmmlD3d12Surface, AmmlDrawSurface, AmmlEvent, AmmlPhase, AmmlStatus, AmmlThread, FramePresent,
    FramePresented, RenderDeviceReset, SurfaceLost, SwapChainResize, SwapChainResized,
};
use amml_runtime::{CapturePoint, ResourceKind};
use windows::Win32::Graphics::Direct3D12::{D3D12_COMMAND_LIST_TYPE_DIRECT, ID3D12CommandQueue, ID3D12Resource};
use windows::Win32::Graphics::Dxgi::{DXGI_ERROR_INVALID_CALL, DXGI_PRESENT_TEST, IDXGISwapChain};
use windows::core::{HRESULT, IUnknown, Interface};

use super::{
    BackBufferCopy, CaptureJob, D3d12Frame, DemandFrame, DrawSurface, DrawWindow, DropCount, FrameFlow, GpuWait,
    MadeSurface, OverlayPath, PresentCost, QueueSlot, StateBackup, SurfaceDemand, SurfaceEnd,
};
use crate::{BiomeTintAdapter, BlockEntityAdapter, EventHub, LoaderState, TextureAdapter, WorldRenderAdapter};

static SHARED: OverlayShared = OverlayShared::new();

/// The process-wide state the DXGI detours reach: a detour has no context pointer, and the vtable it hooks is shared
/// by every chain of the process, so there is one overlay per process. The render side (`FrameFlow`) sits behind a
/// lock that the render thread takes in a Present or ResizeBuffers detour; events are raised with the lock released,
/// so a listener may call into DXGI again.
///
/// Every detour part runs inside `contain`: a panic in loader code is logged once, switches the overlay off, and the
/// detour still calls the original exactly once.
///
/// A D3D11 frame with `FramePresent` listeners and a surface: the pipeline state is saved
/// and the copy window opened before the first listener; both are drop guards, undone after the last listener
/// (also when a panic unwinds), before the original Present. The surface fields are written back after each
/// listener. `SurfaceLost` is raised before the loader drops anything, `RenderDeviceReset` after a new device is made.
///
/// On demand: when every `FramePresent` listener listens at `FramePresent::ON_DEMAND_VERSION` and no capture is to be
/// copied, the frame makes no surface before the listeners. They get the device, size and format only; the first
/// `prepare_surface` (or `copy_back_buffer`) of the frame makes the surface and sets up the same guards
/// (`SurfaceDemand`), and the later listeners get it in the event. A frame where no listener asks takes no back
/// buffer, makes no view and saves no state. `AMML_PERF=1` adds a `perf` line of the present times (`PresentCost`).
///
/// D3D12 path (a D3D12 chain): a listener at `FramePresent::D3D12_VERSION` gets the size, format and epoch, an older
/// one an empty surface and one warning for each bind. The first `prepare_d3d12`, copy or due capture of a frame opens
/// one command list (`SurfaceDemand` holds it), which every listener and capture shares; it is submitted once after the
/// raise and before the original Present, and dropped when a listener panicked. After a panic the list is not lent
/// again in that frame. A frame that needs none opens none.
///
/// GPU waits: before anything the GPU may still use is released (a resize, the end of a surface, shutdown, after a
/// panic) and before a mod's `disable`, `settle_gpu` waits for the D3D12 frames, at most `GPU_LIMIT`. When that is not
/// enough, the overlay is off for the session, the loader keeps every object, and neither `SurfaceLost` nor the waiting
/// `disable` is called.
///
/// A dropped frame (the list was not submitted): at the next present the loader waits for the GPU and ends the surface
/// with `FRAME_DROPPED`; the textures, meshes and ghost entities in the world stay. The drop that spends
/// `DropCount::LIMIT` is raised with `DEVICE_CHANGED` instead, the loader lets go of the game's device and queue, and
/// the overlay is off for the session. When no device can be made after a dropped frame, or the device goes while there
/// is none, `SurfaceLost` with `DEVICE_CHANGED` carries the epoch the dropped frame had.
///
/// Captures (`CaptureService`): each frame of the bound chain first reads the copies in flight that are ready. A
/// frame with a surface then copies the `GameOnly` jobs before the first listener and the `WithOverlays` jobs after
/// the `NORMAL` band (the render targets are unbound for that copy); a frame with no `FramePresent` listener copies
/// both in one. A frame with a capture to copy has a surface also when no mod draws. The copies dropped with the
/// device fail their jobs, and so do screenshot requests that found no frame with a surface in time
/// (`CaptureService::expire_shots`).
pub struct OverlayShared {
    state: OnceLock<&'static LoaderState>,
    // Set once every required hook is in; until then the detours only call the original.
    armed: AtomicBool,
    // Set after a panic in a detour part; the detours then only call the original.
    disabled: AtomicBool,
    // Set after a wait for the GPU gave up; later waits only look, they do not sleep.
    hung: AtomicBool,
    queue: QueueSlot,
    // The outermost presents of the bound chain so far; the last one is the frame id of the present.
    presents: AtomicU64,
    // Set while `FramePresent` listeners run with a surface lent to them.
    drawing: AtomicBool,
    // A resize inside `FramePresent` was logged.
    nested_resize_logged: AtomicBool,
    flow: Mutex<FrameFlow>,
    cost: PresentCost,
}

impl OverlayShared {
    // Resource kinds bound to the render device, taken at `SurfaceLost`. None exist yet; capture stream slots are CPU
    // memory and are not among them.
    const RENDER_KINDS: [ResourceKind; 0] = [];
    /// The longest wait for the GPU.
    pub const GPU_LIMIT: Duration = Duration::from_secs(2);

    const fn new() -> Self {
        Self {
            state: OnceLock::new(),
            armed: AtomicBool::new(false),
            disabled: AtomicBool::new(false),
            hung: AtomicBool::new(false),
            queue: QueueSlot::new(),
            presents: AtomicU64::new(0),
            drawing: AtomicBool::new(false),
            nested_resize_logged: AtomicBool::new(false),
            flow: Mutex::new(FrameFlow::new()),
            cost: PresentCost::new(),
        }
    }

    pub fn global() -> &'static Self {
        &SHARED
    }

    /// Takes the one overlay of the process for `state`. False when it was taken already.
    pub fn claim(&self, state: &'static LoaderState) -> bool {
        let claimed = self.state.set(state).is_ok();
        if claimed {
            self.cost.read_env();
        }
        claimed
    }

    /// The hooks are in: the detours start to work.
    pub fn arm(&self) {
        self.armed.store(true, Ordering::Release);
    }

    /// The surface counts and the `perf` times of the presents.
    pub fn cost(&self) -> &PresentCost {
        &self.cost
    }

    pub fn present_count(&self) -> u64 {
        self.presents.load(Ordering::Acquire)
    }

    /// True while the detours work and a swap chain is bound.
    pub fn is_bound(&self) -> bool {
        self.ready().is_some() && self.lock_flow().targets().is_bound()
    }

    /// The `ExecuteCommandLists` queue kept for the D3D12 path.
    pub fn queue(&self) -> &QueueSlot {
        &self.queue
    }

    /// Before the original Present of `chain`. For the outermost, non-test present of the bound chain: raises
    /// `SurfaceLost` when the surface ended, `RenderDeviceReset` when a new device was made, and `FramePresent` with
    /// the frame's surface; gives the frame id.
    pub fn before_present(&'static self, chain: *mut c_void, sync: u32, flags: u32, outermost: bool) -> Option<u64> {
        if !outermost || flags & DXGI_PRESENT_TEST.0 != 0 {
            return None;
        }
        let state = self.ready()?;
        self.contain("Present", None, || {
            let since = self.cost.begin_frame();
            // SAFETY: DXGI calls Present with a live swap chain for the call.
            let chain = unsafe { IDXGISwapChain::from_raw_borrowed(&chain) }?;
            if state.shutdown().is_closing() {
                if self.settle_gpu() == GpuWait::Done {
                    self.lock_flow().close();
                    self.settle(state);
                }
                return None;
            }
            let end = self.lock_flow().loss(chain);
            if let Some(end) = end
                && !self.end_surface(state, end, |flow| flow.end_surface(&self.queue, end))
            {
                return None;
            }
            let spent = self.lock_flow().drops_spent();
            if spent {
                curia::error!("overlay dropped too many frames, the overlay is off for this session", {
                    frames: DropCount::LIMIT
                });
                self.disabled.store(true, Ordering::Release);
                // A loss that came before the last drop's own end may have let a queue be kept again. The store above
                // is first, so no later submit is kept.
                self.queue.clear();
                return None;
            }
            if !self.lock_flow().present(state, &self.queue, chain) {
                return None;
            }
            let frame = self.presents.fetch_add(1, Ordering::AcqRel) + 1;
            let lowest = state.events().lowest_version(FramePresent::ID);
            let listeners = lowest.is_some();
            let capturing = state.capture().has_work();
            let on_demand = !capturing && lowest.is_some_and(|version| version >= FramePresent::ON_DEMAND_VERSION);
            let wanted = listeners || capturing || self.lock_flow().capture_in_flight();
            // The device is made, and a new one announced, before the frame's targets exist, so a reset listener
            // finds no back buffer held by the loader.
            let ready = wanted && {
                let mut flow = self.lock_flow();
                flow.ensure_device(&self.queue, chain)
            };
            let failed = self.lock_flow().start_failed_after_drop();
            if failed && !self.end_surface(state, SurfaceEnd::NewDevice, |_| {}) {
                return None;
            }
            let reset = self.lock_flow().take_reset();
            if let Some(epoch) = reset {
                let mut event = RenderDeviceReset {
                    header: EventHub::header::<RenderDeviceReset>(AmmlPhase::AFTER),
                    device_epoch: epoch,
                };
                state.events().raise(&mut event, &state.events().context_on(AmmlThread::RENDER));
            }
            let reads = self.lock_flow().poll_captures();
            for read in reads {
                state.capture().deliver(read);
            }
            let d3d12 = self.lock_flow().path() == OverlayPath::D3d12;
            if d3d12 {
                self.draw_d3d12(state, frame, sync, flags, chain, ready, listeners);
            } else if on_demand {
                let waiting = if ready { self.lock_flow().waiting_surface(state, chain) } else { None };
                match waiting {
                    Some(waiting) => self.draw_on_demand(state, frame, sync, flags, chain, waiting),
                    None => self.draw(state, frame, sync, flags, None, listeners),
                }
            } else {
                let drawn = ready && (listeners || capturing);
                let made_since = self.cost.clock();
                let surface = if drawn { self.lock_flow().surface(state, chain) } else { None };
                if surface.is_some() {
                    self.cost.note_surface(false, made_since);
                }
                self.draw(state, frame, sync, flags, surface, listeners);
            }
            if capturing {
                // A frame with a surface took every waiting screenshot above, except a D3D12 frame with no free buffer
                // or no list, whose requests also wait here, within their limit.
                state.capture().expire_shots(Instant::now());
            }
            self.settle(state);
            self.cost.end_frame(since, || self.lock_flow().path());
            Some(frame)
        })
    }

    /// The surface of the `FramePresent` this thread is raising now, made on the first call of the frame
    /// (`AmmlOverlayTable::prepare_surface`). `NOT_AVAILABLE` while the detours do not work, `REFUSED` outside an
    /// on-demand raise on this thread, `NOT_READY` when the frame can have no surface.
    pub fn prepare_surface(&'static self) -> Result<AmmlDrawSurface, AmmlStatus> {
        let Some(state) = self.ready() else {
            return Err(AmmlStatus::NOT_AVAILABLE);
        };
        self.contain("prepare_surface", Err(AmmlStatus::NOT_READY), || {
            SurfaceDemand::prepare(|chain| {
                let since = self.cost.clock();
                let surface = self.lock_flow().surface(state, chain)?;
                self.cost.note_surface(true, since);
                let since = self.cost.clock();
                let made = MadeSurface::open(surface, &self.drawing);
                self.cost.note_state_save(since);
                Some(made)
            })
        })
    }

    /// The D3D12 surface of the `FramePresent` this thread is raising now; the first call of a frame opens its list
    /// (`AmmlOverlayTable::prepare_d3d12`). `NOT_AVAILABLE` while the detours do not work, `REFUSED` outside a raise on
    /// this thread, `NOT_READY` on the D3D11 path and when the frame can have no surface.
    pub fn prepare_d3d12(&'static self) -> Result<AmmlD3d12Surface, AmmlStatus> {
        if self.ready().is_none() {
            return Err(AmmlStatus::NOT_AVAILABLE);
        }
        self.contain("prepare_d3d12", Err(AmmlStatus::NOT_READY), || {
            SurfaceDemand::with_d3d12(|chain| self.open_frame(chain, true), D3d12Frame::surface)
        })
    }

    /// Records a copy of the back buffer, as drawn so far, into the `ID3D12Resource` at `dest`
    /// (`AmmlOverlayTable::copy_back_buffer_d3d12`). The statuses of `prepare_d3d12`, and those of
    /// `D3d12Frame::copy_to`; `INVALID_ARGUMENT` for an object that is no D3D12 resource.
    ///
    /// # Safety
    /// `dest` points to a live COM object for the call. It is not read when the call is refused before the copy.
    pub unsafe fn copy_back_buffer_d3d12(&'static self, dest: *mut c_void) -> AmmlStatus {
        if self.ready().is_none() {
            return AmmlStatus::NOT_AVAILABLE;
        }
        self.contain("copy_back_buffer_d3d12", AmmlStatus::NOT_READY, || {
            let copied = SurfaceDemand::with_d3d12(
                |chain| self.open_frame(chain, true),
                |open, _| {
                    // SAFETY: the caller promises `dest` is a live COM object for the call.
                    let dest = unsafe { IUnknown::from_raw_borrowed(&dest) };
                    let Some(dest) = dest.and_then(|dest| dest.cast::<ID3D12Resource>().ok()) else {
                        return Err(AmmlStatus::INVALID_ARGUMENT);
                    };
                    open.copy_to(&dest)
                },
            );
            copied.and_then(|copied| copied).err().unwrap_or(AmmlStatus::OK)
        })
    }

    /// After the original Present of frame `frame`, which gave `result` and took `inside`: notes a lost device and
    /// raises `FramePresented`.
    pub fn after_present(&'static self, frame: u64, result: HRESULT, inside: Duration) {
        let Some(state) = self.ready() else {
            return;
        };
        self.contain("Present", (), || {
            self.cost.note_present(inside);
            let lost = self.lock_flow().is_lost_result(result);
            if lost {
                self.end_surface(state, SurfaceEnd::NewDevice, |flow| flow.device_lost(&self.queue, result));
            }
            let mut event = FramePresented {
                header: EventHub::header::<FramePresented>(AmmlPhase::AFTER),
                frame_id: frame,
                result: result.0,
                cpu_us: u32::try_from(inside.as_micros()).unwrap_or(u32::MAX),
            };
            state.events().raise(&mut event, &state.events().context_on(AmmlThread::RENDER));
        });
    }

    /// Before the original `ResizeBuffers` of `chain` with `count` buffers of `width` x `height`. For the bound
    /// chain: every back buffer reference is dropped, `SwapChainResize` is raised, and the size to pass on is given
    /// (a side a listener wrote as 0 keeps what the game asked). `None` for any other chain and while the loader
    /// shuts down; the original then gets the game's arguments.
    pub fn before_resize(&'static self, chain: *mut c_void, count: u32, width: u32, height: u32) -> Option<(u32, u32)> {
        let state = self.ready()?;
        self.contain("ResizeBuffers", None, || {
            // SAFETY: DXGI calls ResizeBuffers with a live swap chain for the call.
            let chain = unsafe { IDXGISwapChain::from_raw_borrowed(&chain) }?;
            if !self.lock_flow().is_bound_chain(chain) {
                return None;
            }
            if self.drawing.load(Ordering::Acquire) || SurfaceDemand::holds_back_buffer() {
                // The frame's surface is lent to the listeners, so its back buffer stays referenced and DXGI refuses
                // the resize; nothing is released under the listeners.
                if !self.nested_resize_logged.swap(true, Ordering::AcqRel) {
                    curia::warn!(
                        "swap chain resize inside FramePresent, refused while the frame holds the back buffer"
                    );
                }
            } else if self.settle_gpu() == GpuWait::TimedOut {
                return None;
            }
            if state.shutdown().is_closing() {
                return None;
            }
            let mut event = SwapChainResize {
                header: EventHub::header::<SwapChainResize>(AmmlPhase::BEFORE),
                width,
                height,
                buffer_count: count,
            };
            state.events().raise(&mut event, &state.events().context_on(AmmlThread::RENDER));
            let given = (Self::side(event.width, width), Self::side(event.height, height));
            if given != (width, height) {
                curia::info!("swap chain resize takes a listener's size", {
                    asked_width: width,
                    asked_height: height,
                    width: given.0,
                    height: given.1
                });
            }
            Some(given)
        })
    }

    /// After the original `ResizeBuffers` of the bound chain, which gave `result`: the window service gets the size
    /// the chain has now, and `SwapChainResized` is raised.
    pub fn after_resize(&'static self, chain: *mut c_void, result: HRESULT) {
        let Some(state) = self.ready() else {
            return;
        };
        self.contain("ResizeBuffers", (), || {
            // SAFETY: as for `before_resize`.
            let Some(chain) = (unsafe { IDXGISwapChain::from_raw_borrowed(&chain) }) else {
                return;
            };
            let drawing = self.drawing.load(Ordering::Acquire) || SurfaceDemand::holds_back_buffer();
            let (size, epoch) = {
                let mut flow = self.lock_flow();
                (flow.after_resize(state, chain), flow.epoch())
            };
            if result.is_err() {
                curia::warn!("swap chain resize failed", {
                    result: format!("{:#x}", result.0),
                    width: size.width,
                    height: size.height
                });
                if result == DXGI_ERROR_INVALID_CALL && !drawing && epoch != 0 {
                    curia::warn!("a back buffer is held outside the loader (a mod, the game or another overlay)", {
                        device_epoch: epoch
                    });
                }
            }
            let mut event = SwapChainResized {
                header: EventHub::header::<SwapChainResized>(AmmlPhase::AFTER),
                ok: u8::from(result.is_ok()),
                _reserved: [0; 3],
                width: size.width,
                height: size.height,
            };
            state.events().raise(&mut event, &state.events().context_on(AmmlThread::RENDER));
        });
    }

    /// An `ExecuteCommandLists` on `queue`, on any thread: the first DIRECT queue is kept for the D3D12 path.
    pub fn offer_queue(&'static self, queue: *mut c_void) {
        let Some(state) = self.ready() else {
            return;
        };
        if state.shutdown().is_closing() || !self.queue.is_empty() {
            return;
        }
        self.contain("ExecuteCommandLists", (), || {
            // SAFETY: D3D12 calls ExecuteCommandLists with a live queue for the call.
            let Some(queue) = (unsafe { ID3D12CommandQueue::from_raw_borrowed(&queue) }) else {
                return;
            };
            // SAFETY: the queue is live.
            if unsafe { queue.GetDesc() }.Type == D3D12_COMMAND_LIST_TYPE_DIRECT {
                self.queue.offer(queue);
            }
        });
    }

    /// Waits until the GPU has finished the D3D12 frames, at most `GPU_LIMIT` in all: a frame open on another thread
    /// first, then the queue. A frame open on this thread is dropped, as it cannot be waited for. `Done` at once on the
    /// D3D11 path. On `TimedOut` the overlay is off for the session, every screenshot and copy not yet answered fails,
    /// and the caller releases nothing the GPU may use.
    /// The flow lock is not held during the wait.
    pub fn settle_gpu(&'static self) -> GpuWait {
        let progress = self.lock_flow().progress();
        let Some(progress) = progress else {
            return GpuWait::Done;
        };
        if progress.open_on_this_thread() {
            // A frame a listener panicked in is dropped for that already, and counts.
            let panicked = SurfaceDemand::is_dropped();
            if let Some(open) = SurfaceDemand::drop_d3d12() {
                if panicked {
                    self.lock_flow().end_frame(open, true);
                } else {
                    self.lock_flow().drop_for_disable(open);
                }
            }
        }
        let limit = if self.hung.load(Ordering::Acquire) { Duration::ZERO } else { Self::GPU_LIMIT };
        let waited = progress.wait_idle(limit);
        if waited == GpuWait::TimedOut {
            // The ring, the captures and the device stay in the flow and are leaked on purpose: every path that would
            // drop them waits here first and then leaves them, since releasing an object the GPU still uses removes the
            // device of the game.
            self.disabled.store(true, Ordering::Release);
            if !self.hung.swap(true, Ordering::AcqRel) {
                curia::error!(
                    "overlay frame did not finish within the limit, the overlay is off for this session and keeps its objects"
                );
                self.fail_captures();
            }
        }
        waited
    }

    // Answers every screenshot and copy that waits, as no present of the overlay will. The flow lock is not held while
    // they fail.
    fn fail_captures(&self) {
        let jobs = self.lock_flow().take_unfinished_copies();
        if let Some(state) = self.state.get() {
            state.capture().fail(jobs);
            state.capture().fail_pending();
        }
    }

    // The loader state while the detours work: armed, not switched off.
    fn ready(&self) -> Option<&'static LoaderState> {
        if !self.armed.load(Ordering::Acquire) || self.disabled.load(Ordering::Acquire) {
            return None;
        }
        self.state.get().copied()
    }

    // A written side of 0 keeps the side the game asked.
    fn side(written: u32, asked: u32) -> u32 {
        if written == 0 { asked } else { written }
    }

    // Raises `SurfaceLost` for `end` when a device was lent (its epoch is not 0), takes the resources of the
    // render-bound kinds, then lets `apply` drop the loader's objects, with the flow lock taken again. False when the
    // GPU did not finish in time: nothing is raised or dropped.
    fn end_surface(&'static self, state: &LoaderState, end: SurfaceEnd, apply: impl FnOnce(&mut FrameFlow)) -> bool {
        // A mod releases its objects at `SurfaceLost`, and frames given to the GPU may still use them.
        if self.settle_gpu() == GpuWait::TimedOut {
            return false;
        }
        let epoch = self.lock_flow().lost_epoch(end.reason());
        if epoch != 0 {
            let mut event = SurfaceLost {
                header: EventHub::header::<SurfaceLost>(AmmlPhase::BEFORE),
                reason: end.reason(),
                _reserved: [0; 7],
                device_epoch: epoch,
            };
            state.events().raise(&mut event, &state.events().context_on(AmmlThread::RENDER));
            for kind in Self::RENDER_KINDS {
                drop(state.resources().take_kind(kind));
            }
            // After a dropped frame, also the last one, the game's device stays, and so does what the game holds on it.
            // No mod uploads that again.
            if !matches!(end, SurfaceEnd::FrameDropped | SurfaceEnd::LastDrop) {
                TextureAdapter::with((), TextureAdapter::device_reset);
                WorldRenderAdapter::with((), WorldRenderAdapter::device_reset);
                BlockEntityAdapter::with((), BlockEntityAdapter::device_reset);
                BiomeTintAdapter::with((), BiomeTintAdapter::device_reset);
            }
        }
        apply(&mut self.lock_flow());
        self.settle(state);
        true
    }

    // Delivers the copies found finished when a device went, and fails the jobs of the copies that will not be made.
    fn settle(&self, state: &LoaderState) {
        let reads = self.lock_flow().take_reads();
        for read in reads {
            state.capture().deliver(read);
        }
        let dropped = self.lock_flow().take_dropped();
        if !dropped.is_empty() {
            state.capture().fail(dropped);
        }
    }

    // Copies the back buffer of `surface` for `jobs`; the jobs of a copy that was not made fail.
    fn copy(&self, state: &LoaderState, surface: &DrawSurface, jobs: Vec<CaptureJob>) {
        if jobs.is_empty() {
            return;
        }
        let failed = self.lock_flow().copy(surface, jobs);
        if !failed.is_empty() {
            state.capture().fail(failed);
        }
    }

    // Raises `FramePresent` for frame `frame` and takes its captures. With a surface, the guards are set up in this order
    // and undone in the reverse one: the `GameOnly` copy made, the state saved, the copy window opened, the draw flag
    // set and the settled frame opened (`prepare_surface` gives the lent surface); the `WithOverlays` copy is made
    // after the `NORMAL` band. With no surface `prepare_surface` gives `NOT_READY`. With no `FramePresent` listener
    // (`listeners` false) both copies are one and nothing is raised.
    fn draw(
        &self,
        state: &LoaderState,
        frame: u64,
        sync: u32,
        flags: u32,
        surface: Option<DrawSurface>,
        listeners: bool,
    ) {
        let lent = surface.as_ref().map_or_else(DrawSurface::empty, DrawSurface::abi);
        let mut event = FramePresent {
            header: EventHub::header::<FramePresent>(AmmlPhase::BEFORE),
            frame_id: frame,
            sync_interval: sync,
            flags,
            surface: lent,
        };
        let context = state.events().context_on(AmmlThread::RENDER);
        let keep = |event: &mut FramePresent| event.surface = lent;
        let Some(surface) = surface else {
            let _settled = SurfaceDemand::open(DemandFrame::settled(None));
            state.events().raise_keeping(&mut event, &context, &keep);
            return;
        };
        let capture = state.capture();
        let mut game_only = capture.due(CapturePoint::BeforeListeners, frame);
        if !listeners {
            game_only.extend(capture.due(CapturePoint::AfterNormalBand, frame));
            self.copy(state, &surface, game_only);
            return;
        }
        self.copy(state, &surface, game_only);
        let since = self.cost.clock();
        let _state = StateBackup::capture(&surface.context);
        let _copy = BackBufferCopy::open(&surface);
        let _drawing = DrawWindow::open(&self.drawing);
        self.cost.note_state_save(since);
        let _settled = SurfaceDemand::open(DemandFrame::settled(Some(lent)));
        let keep = |event: &mut FramePresent, _: bool| keep(event);
        state.events().raise_split_keeping(&mut event, &context, &keep, AmmlBand::NORMAL, |_| {
            let with_overlays = capture.due(CapturePoint::AfterNormalBand, frame);
            if !with_overlays.is_empty() {
                // SAFETY: the context is the frame's, on the render thread; binding no target takes no object, and
                // the state backup puts the listeners' targets back after the last listener.
                unsafe { surface.context.OMSetRenderTargets(None, None) };
                self.copy(state, &surface, with_overlays);
            }
        });
    }

    // Raises `FramePresent` for frame `frame` of `chain` to listeners that take the surface on demand: they get
    // `waiting` until one asks, and the made surface after that. The surface and its guards go when the raise ends.
    fn draw_on_demand(
        &self,
        state: &LoaderState,
        frame: u64,
        sync: u32,
        flags: u32,
        chain: &IDXGISwapChain,
        waiting: AmmlDrawSurface,
    ) {
        let mut event = FramePresent {
            header: EventHub::header::<FramePresent>(AmmlPhase::BEFORE),
            frame_id: frame,
            sync_interval: sync,
            flags,
            surface: waiting,
        };
        let context = state.events().context_on(AmmlThread::RENDER);
        let keep = |event: &mut FramePresent| event.surface = SurfaceDemand::current().unwrap_or(waiting);
        let demand = SurfaceDemand::open(DemandFrame::new(chain.clone(), waiting));
        state.events().raise_keeping(&mut event, &context, &keep);
        drop(demand);
    }

    // Raises `FramePresent` for frame `frame` of the D3D12 `chain` and takes its captures. `ready` is false while there
    // is no device; the frame then has no surface. With no `FramePresent` listener (`listeners` false) both copies are
    // one and nothing is raised.
    #[allow(clippy::too_many_arguments)]
    fn draw_d3d12(
        &self,
        state: &LoaderState,
        frame: u64,
        sync: u32,
        flags: u32,
        chain: &IDXGISwapChain,
        ready: bool,
        listeners: bool,
    ) {
        let waiting = if ready { self.lock_flow().d3d12_surface() } else { None };
        let lent = waiting.unwrap_or_else(DrawSurface::empty);
        let demand = SurfaceDemand::open(DemandFrame::d3d12(waiting.map(|_| chain.clone()), lent));
        let mut panicked = false;
        let keep = |_: &mut FramePresent, listener_panicked: bool| {
            if listener_panicked {
                SurfaceDemand::note_drop();
            }
        };
        if listeners {
            if waiting.is_some() {
                self.record_d3d12(state, frame, &[CapturePoint::BeforeListeners]);
            }
            let mut event = FramePresent {
                header: EventHub::header::<FramePresent>(AmmlPhase::BEFORE),
                frame_id: frame,
                sync_interval: sync,
                flags,
                surface: lent,
            };
            let context = state.events().context_on(AmmlThread::RENDER);
            let lend = |event: &mut FramePresent, owner: usize, version: u32| {
                if version >= FramePresent::D3D12_VERSION {
                    event.surface = lent;
                } else {
                    event.surface = DrawSurface::empty();
                    self.warn_old_listener(state, owner, version);
                }
            };
            let between = |_: &mut FramePresent| {
                if waiting.is_some() {
                    self.record_d3d12(state, frame, &[CapturePoint::AfterNormalBand]);
                }
            };
            let report =
                state.events().raise_split_lending(&mut event, &context, &lend, &keep, AmmlBand::NORMAL, between);
            panicked = !report.panicked_owners.is_empty();
        } else if waiting.is_some() {
            self.record_d3d12(state, frame, &[CapturePoint::BeforeListeners, CapturePoint::AfterNormalBand]);
        }
        if let Some(open) = SurfaceDemand::take_d3d12() {
            // Nothing reaches the queue once the overlay is off.
            let off = self.disabled.load(Ordering::Acquire);
            self.lock_flow().end_frame(open, panicked || off);
        }
        drop(demand);
    }

    // Records the copy due at `points` of present `frame` in this frame's list, which it opens when needed. With no
    // free buffer or no list, the streams count a skip and the screenshots wait. After a listener panicked the copies
    // fail with the frame.
    fn record_d3d12(&self, state: &LoaderState, frame: u64, points: &[CapturePoint]) {
        if self.disabled.load(Ordering::Acquire) {
            return;
        }
        let capture = state.capture();
        let skip = || points.iter().for_each(|&point| capture.skip(point, frame));
        if !self.lock_flow().has_free_capture() {
            skip();
            return;
        }
        // A screenshot is taken from the book only once there is a list to record it in.
        if capture.shot_waits(points)
            && !SurfaceDemand::is_dropped()
            && SurfaceDemand::with_d3d12(|chain| self.open_frame(chain, false), |_, _| ()).is_err()
        {
            skip();
            return;
        }
        let mut jobs = Vec::new();
        for &point in points {
            jobs.append(&mut capture.due(point, frame));
        }
        if jobs.is_empty() {
            return;
        }
        let mut jobs = Some(jobs);
        let recorded = SurfaceDemand::with_d3d12(
            |chain| self.open_frame(chain, false),
            |open, _| jobs.take().map(|jobs| self.lock_flow().record_capture(open, jobs)),
        );
        match recorded {
            Ok(failed) => capture.fail(failed.unwrap_or_default()),
            Err(_) if SurfaceDemand::is_dropped() => capture.fail(jobs.unwrap_or_default()),
            Err(_) => capture.miss(jobs.unwrap_or_default()),
        }
    }

    // Opens the frame's list, counted as a surface made; `asked` when a listener asked for it.
    fn open_frame(&self, chain: &IDXGISwapChain, asked: bool) -> Option<D3d12Frame> {
        if self.disabled.load(Ordering::Acquire) {
            return None;
        }
        let since = self.cost.clock();
        let open = self.lock_flow().open_frame(chain)?;
        self.cost.note_surface(asked, since);
        Some(open)
    }

    fn warn_old_listener(&self, state: &LoaderState, owner: usize, version: u32) {
        if !self.lock_flow().note_old_listener(owner) {
            return;
        }
        let name = state.lock_mods().get(owner).map(|record| record.id.clone()).unwrap_or_default();
        curia::warn!("mod draws with D3D11 only, nothing of it is shown in this D3D12 game; update the mod", {
            mod_name: name,
            listener_version: version
        });
    }

    // Runs `body` for detour `entry` and gives its value. A panic is logged once, switches the overlay off, drops
    // every back buffer reference, and gives `fallback`, so the detour still calls the original.
    fn contain<T>(&'static self, entry: &'static str, fallback: T, body: impl FnOnce() -> T) -> T {
        match std::panic::catch_unwind(AssertUnwindSafe(body)) {
            Ok(value) => value,
            Err(_) => {
                if !self.disabled.swap(true, Ordering::AcqRel) {
                    curia::error!("overlay detour panicked, the overlay is off for this session", { entry: entry });
                }
                let released = std::panic::catch_unwind(AssertUnwindSafe(|| {
                    // An open list goes before the ring it came from.
                    drop(SurfaceDemand::take_d3d12());
                    if self.settle_gpu() == GpuWait::Done {
                        self.lock_flow().close();
                        if let Some(state) = self.state.get() {
                            self.settle(state);
                        }
                    }
                }));
                if released.is_err() {
                    curia::error!("overlay could not drop its back buffer references after a panic");
                }
                fallback
            }
        }
    }

    // A panic while the lock was held switched the overlay off; the plain data inside is still usable.
    fn lock_flow(&self) -> MutexGuard<'_, FrameFlow> {
        self.flow.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
