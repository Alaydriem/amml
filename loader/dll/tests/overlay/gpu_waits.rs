use std::ffi::c_void;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use amml::{ModListener, ModLoader, ModPhase, OverlayService, OverlayShared};
use amml_abi::{
    AmmlApi, AmmlBand, AmmlD3d12Surface, AmmlEvent, AmmlEventContext, AmmlEventHeader, AmmlOverlayTable, AmmlServices,
    AmmlShotLayers, AmmlStatus, AmmlSurfaceLoss, EventCallbackFn, FramePresent, ScreenshotWritten, SurfaceLost,
    SwapChainResize,
};
use amml_runtime::{ModRegistry, ModSpec};
use windows::Win32::Graphics::Direct3D12::{
    D3D12_CPU_DESCRIPTOR_HANDLE, D3D12_FENCE_FLAG_NONE, ID3D12Device, ID3D12Fence, ID3D12GraphicsCommandList,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_UNKNOWN;
use windows::Win32::Graphics::Dxgi::{
    DXGI_ERROR_INVALID_CALL, DXGI_PRESENT_DO_NOT_WAIT, DXGI_SWAP_CHAIN_FLAG, IDXGISwapChain1,
};
use windows::core::{IUnknown, Interface};

use crate::support::{D3d12Window, EventsMod, Harness, LogFile, SwapWindow};

// One line per thing a listener saw.
static SEEN: Mutex<Vec<String>> = Mutex::new(Vec::new());
static TABLE: AtomicUsize = AtomicUsize::new(0);
// The presents on which the panicking listener panics, counted down.
static PANICS: AtomicU32 = AtomicU32::new(0);
// Set once a listener is inside its frame.
static STARTED: AtomicBool = AtomicBool::new(false);
// Set once the disable that a listener waits for has returned.
static DISABLED: AtomicBool = AtomicBool::new(false);
// The mod the next frame disables.
static NEXT: AtomicUsize = AtomicUsize::new(0);
// The mods folder, for listeners that read what the mod wrote.
static MODS: OnceLock<PathBuf> = OnceLock::new();
static STATE: OnceLock<&'static amml::LoaderState> = OnceLock::new();
// The game's chain, and the marker fence behind the loader's frames.
static CHAIN: AtomicUsize = AtomicUsize::new(0);
static MARKER: AtomicUsize = AtomicUsize::new(0);

const RED: [f32; 4] = [1.0, 0.0, 0.0, 1.0];
const GREEN: [f32; 4] = [0.0, 1.0, 0.0, 1.0];
// Owners of the test's own listeners, apart from the indices of the loaded mods.
const DRAW_MOD: usize = 10;
const OTHER_MOD: usize = 11;
const GPU_LINE: &str = "overlay frame did not finish within the limit";
const DROP_LINE: &str = "overlay dropped too many frames";

fn seen() -> Vec<String> {
    SEEN.lock().unwrap().clone()
}

fn note(line: String) {
    SEEN.lock().unwrap().push(line);
}

fn forget_seen() {
    SEEN.lock().unwrap().clear();
}

fn table() -> &'static AmmlOverlayTable {
    let table = TABLE.load(Ordering::SeqCst);
    // SAFETY: the test stored the loader's overlay table, which lives for the process.
    unsafe { &*std::ptr::with_exposed_provenance::<AmmlOverlayTable>(table) }
}

fn prepare_d3d12() -> Result<AmmlD3d12Surface, AmmlStatus> {
    let mut out = std::mem::MaybeUninit::<AmmlD3d12Surface>::zeroed();
    // SAFETY: `out` is writable for the call.
    let status = unsafe { table().prepare_d3d12.unwrap()(out.as_mut_ptr()) };
    // SAFETY: all zero bytes are a valid surface, and the loader writes a whole one on `OK`.
    if status == AmmlStatus::OK { Ok(unsafe { out.assume_init() }) } else { Err(status) }
}

// Opens the frame's list and clears the back buffer red.
fn draw() {
    let Ok(made) = prepare_d3d12() else {
        return;
    };
    // SAFETY: a D3D12 surface lends a live `ID3D12GraphicsCommandList` for the listener call.
    let list = unsafe { ID3D12GraphicsCommandList::from_raw_borrowed(&made.list) }.unwrap();
    // SAFETY: the list is open and the view is of the back buffer in the render target state.
    unsafe { list.ClearRenderTargetView(D3D12_CPU_DESCRIPTOR_HANDLE { ptr: made.target }, &RED, None) };
}

fn disable_lines(name: &str) -> usize {
    EventsMod::lines_of(MODS.get().unwrap(), name, "disable listen").len()
}

// True when the GPU has passed `MARKER`, given a short time to get there after the frames before it.
fn gpu_reached_marker() -> bool {
    let raw = std::ptr::with_exposed_provenance_mut::<c_void>(MARKER.load(Ordering::SeqCst));
    // SAFETY: the test keeps the fence live while it presents.
    let marker = unsafe { ID3D12Fence::from_raw_borrowed(&raw) }.unwrap();
    let start = Instant::now();
    // SAFETY: the fence is live.
    while unsafe { marker.GetCompletedValue() } == 0 {
        if start.elapsed() > Duration::from_millis(50) {
            return false;
        }
        thread::sleep(Duration::from_millis(1));
    }
    true
}

// Signals a new fence behind everything sent to the queue so far.
fn set_marker(window: &D3d12Window) -> ID3D12Fence {
    // SAFETY: the device is live.
    let marker: ID3D12Fence = unsafe { window.device().CreateFence(0, D3D12_FENCE_FLAG_NONE) }.unwrap();
    // SAFETY: the queue and the fence are live.
    unsafe { window.queue.Signal(&marker, 1) }.unwrap();
    MARKER.store(marker.as_raw().expose_provenance(), Ordering::SeqCst);
    marker
}

fn open_gate(gate: &ID3D12Fence) {
    // SAFETY: the fence is live.
    unsafe { gate.Signal(1) }.unwrap();
}

// Opens the gate from another thread after `delay`.
fn open_gate_after(gate: &ID3D12Fence, delay: Duration) -> JoinHandle<()> {
    let address = gate.as_raw().expose_provenance();
    thread::spawn(move || {
        thread::sleep(delay);
        let raw = std::ptr::with_exposed_provenance_mut::<c_void>(address);
        // SAFETY: the caller keeps the fence live until it has joined this thread.
        open_gate(unsafe { ID3D12Fence::from_raw_borrowed(&raw) }.unwrap());
    })
}

// A present that does not wait in DXGI when the queue is blocked.
fn present_blocked(window: &D3d12Window) {
    // SAFETY: the chain is live.
    let _ = unsafe { window.chain.Present(0, DXGI_PRESENT_DO_NOT_WAIT) };
}

fn device_references(device: &ID3D12Device) -> u32 {
    let unknown: IUnknown = device.cast().unwrap();
    // SAFETY: the object is live, and the reference added is released at once.
    unsafe {
        (unknown.vtable().AddRef)(unknown.as_raw());
        (unknown.vtable().Release)(unknown.as_raw())
    }
}

fn wait_for_start() {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !STARTED.load(Ordering::SeqCst) {
        assert!(Instant::now() < deadline, "no listener started");
        thread::yield_now();
    }
}

// Disables mod 0 on another thread once a listener is inside its frame.
fn disable_when_started() -> JoinHandle<()> {
    let state = *STATE.get().unwrap();
    thread::spawn(move || {
        wait_for_start();
        ModLoader::new(state).disable_one(0);
        DISABLED.store(true, Ordering::SeqCst);
    })
}

unsafe extern "C" fn on_draw(_: *mut AmmlEventHeader, _: *const AmmlEventContext, _: *mut c_void) -> AmmlStatus {
    draw();
    AmmlStatus::OK
}

unsafe extern "C" fn on_panicking(_: *mut AmmlEventHeader, _: *const AmmlEventContext, _: *mut c_void) -> AmmlStatus {
    draw();
    let panics = PANICS.fetch_update(Ordering::SeqCst, Ordering::SeqCst, |left| left.checked_sub(1)).is_ok();
    if panics { AmmlStatus::PANICKED } else { AmmlStatus::OK }
}

// Keeps the frame open for a while and notes whether the mod was disabled in that time.
unsafe extern "C" fn on_slow(_: *mut AmmlEventHeader, _: *const AmmlEventContext, _: *mut c_void) -> AmmlStatus {
    draw();
    STARTED.store(true, Ordering::SeqCst);
    thread::sleep(Duration::from_millis(300));
    note(format!("in frame disabled={}", disable_lines("events")));
    AmmlStatus::OK
}

unsafe extern "C" fn on_old(_: *mut AmmlEventHeader, _: *const AmmlEventContext, _: *mut c_void) -> AmmlStatus {
    AmmlStatus::OK
}

unsafe extern "C" fn on_disabling(_: *mut AmmlEventHeader, _: *const AmmlEventContext, _: *mut c_void) -> AmmlStatus {
    draw();
    if !DISABLED.swap(true, Ordering::SeqCst) {
        let start = Instant::now();
        ModLoader::new(STATE.get().unwrap()).disable_one(0);
        note(format!("disabled={} quick={}", disable_lines("events"), start.elapsed() < Duration::from_secs(1)));
    }
    AmmlStatus::OK
}

// Disables one more mod from inside each frame, after its list is open, until `FOUR_MODS` are gone.
unsafe extern "C" fn on_disabling_each(
    _: *mut AmmlEventHeader,
    _: *const AmmlEventContext,
    _: *mut c_void,
) -> AmmlStatus {
    draw();
    let next = NEXT.load(Ordering::SeqCst);
    if next < FOUR_MODS.len() {
        NEXT.store(next + 1, Ordering::SeqCst);
        ModLoader::new(STATE.get().unwrap()).disable_one(next);
    }
    AmmlStatus::OK
}

// Keeps the frame open for longer than the loader waits.
unsafe extern "C" fn on_too_slow(_: *mut AmmlEventHeader, _: *const AmmlEventContext, _: *mut c_void) -> AmmlStatus {
    draw();
    STARTED.store(true, Ordering::SeqCst);
    thread::sleep(Duration::from_millis(2500));
    AmmlStatus::OK
}

unsafe extern "C" fn on_written(event: *mut AmmlEventHeader, _: *const AmmlEventContext, _: *mut c_void) -> AmmlStatus {
    // SAFETY: the loader raises `overlay.screenshot_written` with a `ScreenshotWritten`.
    let written = unsafe { &*event.cast::<ScreenshotWritten>() };
    note(format!("written {} ok={}", written.id, written.ok));
    AmmlStatus::OK
}

// A D3D11 listener that holds its frame until the disable on the other thread has returned.
unsafe extern "C" fn on_d3d11(_: *mut AmmlEventHeader, _: *const AmmlEventContext, _: *mut c_void) -> AmmlStatus {
    STARTED.store(true, Ordering::SeqCst);
    let start = Instant::now();
    while !DISABLED.load(Ordering::SeqCst) && start.elapsed() < Duration::from_secs(1) {
        thread::sleep(Duration::from_millis(5));
    }
    note(format!("disabled in frame={}", DISABLED.load(Ordering::SeqCst)));
    AmmlStatus::OK
}

unsafe extern "C" fn on_resizing(_: *mut AmmlEventHeader, _: *const AmmlEventContext, _: *mut c_void) -> AmmlStatus {
    draw();
    let raw = std::ptr::with_exposed_provenance_mut::<c_void>(CHAIN.load(Ordering::SeqCst));
    // SAFETY: the test keeps the chain live while it presents.
    let chain = unsafe { IDXGISwapChain1::from_raw_borrowed(&raw) }.unwrap();
    // SAFETY: the chain is live; 0 buffers and an unknown format keep what the chain has.
    let resized = unsafe { chain.ResizeBuffers(0, 128, 128, DXGI_FORMAT_UNKNOWN, DXGI_SWAP_CHAIN_FLAG(0)) };
    note(format!("resize refused={}", resized.is_err_and(|error| error.code() == DXGI_ERROR_INVALID_CALL)));
    AmmlStatus::OK
}

unsafe extern "C" fn on_resize(_: *mut AmmlEventHeader, _: *const AmmlEventContext, _: *mut c_void) -> AmmlStatus {
    note(format!("resize gpu done={}", gpu_reached_marker()));
    AmmlStatus::OK
}

unsafe extern "C" fn on_lost(event: *mut AmmlEventHeader, _: *const AmmlEventContext, _: *mut c_void) -> AmmlStatus {
    // SAFETY: the loader raises `overlay.surface_lost` with a `SurfaceLost`.
    let lost = unsafe { &*event.cast::<SurfaceLost>() };
    note(format!("lost reason={} epoch={}", lost.reason.0, lost.device_epoch));
    AmmlStatus::OK
}

unsafe extern "C" fn on_lost_checking(
    _: *mut AmmlEventHeader,
    _: *const AmmlEventContext,
    _: *mut c_void,
) -> AmmlStatus {
    note(format!("lost gpu done={}", gpu_reached_marker()));
    AmmlStatus::OK
}

fn listen(harness: &Harness, event: &str, version: u32, owner: usize, band: AmmlBand, callback: EventCallbackFn) {
    let listener = ModListener { owner, callback, user: 0 };
    harness.state.events().listen(event, version, band, listener).unwrap();
}

fn drawing(harness: &Harness, owner: usize, band: AmmlBand, callback: EventCallbackFn) {
    listen(harness, FramePresent::ID, FramePresent::D3D12_VERSION, owner, band, callback);
}

// A loader with the overlay installed, the gate open and the `events` mods of `mods` enabled, the first as mod 0.
fn start(mods: &[(&str, &[&str])]) -> Harness {
    let harness = Harness::start();
    for (name, features) in mods {
        let dll = EventsMod::build(name, features);
        harness.install_mod("events", name, &dll, &format!("{}.dll", name.replace('-', "_")), 3);
    }
    let loader = ModLoader::new(harness.state);
    let specs: Vec<ModSpec> = if mods.is_empty() {
        Vec::new()
    } else {
        ModRegistry::new(ModRegistry::MAX_MODS).scan(&harness.mods()).unwrap().mods
    };
    assert!(loader.load_all(&specs).iter().all(|report| report.is_ok()));
    assert!(loader.enable_all().iter().all(|report| report.is_ok()));
    MODS.set(harness.mods()).unwrap();
    assert!(STATE.set(harness.state).is_ok());
    assert!(OverlayService::install(harness.state));
    // SAFETY: the loader's tables live for the process.
    let services = unsafe { AmmlApi::services(harness.state.api()) }.unwrap();
    // SAFETY: as above.
    let overlay = unsafe { AmmlServices::overlay(services) }.unwrap();
    TABLE.store(overlay.expose_provenance(), Ordering::SeqCst);
    harness.state.events().gate().open();
    harness
}

const ONE_MOD: [(&str, &[&str]); 1] = [("events", &[])];

const FOUR_MODS: [(&str, &[&str]); 4] = [
    ("events", &[]),
    ("events-optional-area", &["optional-area"]),
    ("events-panic", &["panic-listener"]),
    ("events-provider", &["provider"]),
];

// A D3D12 window whose queue the loader has seen and whose chain it has bound.
fn bound() -> D3d12Window {
    let window = D3d12Window::new();
    window.submit();
    window.present();
    forget_seen();
    window
}

fn phase(harness: &Harness, index: usize) -> ModPhase {
    ModLoader::new(harness.state).phases()[index].1
}

fn loader_log(harness: &Harness, needle: &str) -> String {
    LogFile::wait_for(&harness.logs().join("loader.log"), needle)
}

#[test]
fn disable_waits_for_the_frame_in_progress_and_the_gpu() {
    let harness = start(&ONE_MOD);
    drawing(&harness, DRAW_MOD, AmmlBand::NORMAL, on_slow);
    let window = D3d12Window::new();
    window.submit();
    let gate = window.block_queue();
    let disabling = disable_when_started();

    present_blocked(&window);

    assert_eq!(seen(), vec!["in frame disabled=0".to_string()]);
    thread::sleep(Duration::from_millis(200));
    assert_eq!(disable_lines("events"), 0, "the GPU still has the frame");
    open_gate(&gate);
    disabling.join().unwrap();
    assert_eq!(disable_lines("events"), 1);
    assert_eq!(phase(&harness, 0), ModPhase::Disabled);
}

#[test]
fn disable_does_not_hold_the_mod_list_while_it_waits() {
    let harness = start(&ONE_MOD);
    drawing(&harness, DRAW_MOD, AmmlBand::FIRST, on_slow);
    let window = bound();
    STARTED.store(false, Ordering::SeqCst);
    // A listener the loader tells about, which needs the mod list on the render thread.
    listen(&harness, FramePresent::ID, FramePresent::ON_DEMAND_VERSION, OTHER_MOD, AmmlBand::LAST, on_old);
    let disabling = disable_when_started();

    let start = Instant::now();
    window.present();

    assert!(start.elapsed() < Duration::from_millis(1500), "{:?}", start.elapsed());
    disabling.join().unwrap();
    assert_eq!(disable_lines("events"), 1);
    assert_eq!(phase(&harness, 0), ModPhase::Disabled);
    let log = loader_log(&harness, "mod draws with D3D11 only");
    assert!(log.contains("mod draws with D3D11 only"), "{log}");
    assert!(!log.contains(GPU_LINE), "{log}");
}

#[test]
fn disable_from_the_drawing_thread_drops_the_open_frame_first() {
    let harness = start(&ONE_MOD);
    drawing(&harness, DRAW_MOD, AmmlBand::NORMAL, on_disabling);
    listen(&harness, SurfaceLost::ID, 1, DRAW_MOD, AmmlBand::NORMAL, on_lost);
    DISABLED.store(true, Ordering::SeqCst);
    let window = bound();
    DISABLED.store(false, Ordering::SeqCst);
    window.clear(&GREEN);
    let buffer = window.back_buffer();

    window.present();

    assert_eq!(seen(), vec!["disabled=1 quick=true".to_string()]);
    assert_eq!(window.pixel(&buffer), [0, 255, 0, 255], "the frame was not sent");
    drop(buffer);
    assert_eq!(phase(&harness, 0), ModPhase::Disabled);
    forget_seen();
    window.present();
    assert_eq!(seen(), vec![format!("lost reason={} epoch=1", AmmlSurfaceLoss::FRAME_DROPPED.0)]);
}

#[test]
fn disable_on_the_d3d11_path_does_not_wait() {
    let harness = start(&ONE_MOD);
    listen(&harness, FramePresent::ID, 1, DRAW_MOD, AmmlBand::NORMAL, on_d3d11);
    let window = SwapWindow::new();
    let disabling = disable_when_started();

    window.present();

    disabling.join().unwrap();
    assert_eq!(seen(), vec!["disabled in frame=true".to_string()]);
    assert_eq!(phase(&harness, 0), ModPhase::Disabled);
}

#[test]
fn disable_does_not_block_a_present_on_another_thread() {
    let harness = start(&ONE_MOD);
    drawing(&harness, DRAW_MOD, AmmlBand::NORMAL, on_draw);
    let window = bound();
    let gate = window.block_queue();
    present_blocked(&window);
    STARTED.store(true, Ordering::SeqCst);
    let disabling = disable_when_started();
    thread::sleep(Duration::from_millis(200));

    let start = Instant::now();
    present_blocked(&window);

    assert!(start.elapsed() < Duration::from_millis(500), "{:?}", start.elapsed());
    assert_eq!(disable_lines("events"), 0, "the disable still waits");
    open_gate(&gate);
    disabling.join().unwrap();
    assert_eq!(disable_lines("events"), 1);
    assert_eq!(phase(&harness, 0), ModPhase::Disabled);
}

#[test]
fn a_gpu_that_never_finishes_ends_the_overlay_and_skips_disable() {
    let harness = start(&[("events", &[]), ("events-provider", &["provider"])]);
    drawing(&harness, DRAW_MOD, AmmlBand::NORMAL, on_draw);
    listen(&harness, SurfaceLost::ID, 1, DRAW_MOD, AmmlBand::NORMAL, on_lost);
    let window = bound();
    let gate = window.block_queue();
    present_blocked(&window);
    let held = device_references(window.device());

    let start = Instant::now();
    ModLoader::new(harness.state).disable_one(0);
    let waited = start.elapsed();

    assert!(waited >= Duration::from_secs(2) && waited < Duration::from_secs(3), "{waited:?}");
    assert_eq!(disable_lines("events"), 0);
    assert_eq!(phase(&harness, 0), ModPhase::Failed);
    assert!(!OverlayShared::global().is_bound());
    assert_eq!(prepare_d3d12().err(), Some(AmmlStatus::NOT_AVAILABLE));
    present_blocked(&window);
    assert_eq!(seen(), Vec::<String>::new(), "no SurfaceLost");
    assert_eq!(device_references(window.device()), held, "the objects are kept");

    // The next disable does not wait again for a GPU that is still behind.
    let start = Instant::now();
    ModLoader::new(harness.state).disable_one(1);
    assert!(start.elapsed() < Duration::from_millis(500), "{:?}", start.elapsed());
    assert_eq!(disable_lines("events-provider"), 0);
    assert_eq!(phase(&harness, 1), ModPhase::Failed);
    let log = loader_log(&harness, GPU_LINE);
    assert_eq!(log.matches(GPU_LINE).count(), 1, "{log}");
    open_gate(&gate);
}

#[test]
fn a_dropped_surface_ends_after_the_gpu_finished() {
    let harness = start(&[]);
    drawing(&harness, DRAW_MOD, AmmlBand::NORMAL, on_panicking);
    listen(&harness, SurfaceLost::ID, 1, DRAW_MOD, AmmlBand::NORMAL, on_lost_checking);
    let window = bound();
    let gate = window.block_queue();
    present_blocked(&window);
    PANICS.store(1, Ordering::SeqCst);
    present_blocked(&window);
    let _marker = set_marker(&window);
    let opening = open_gate_after(&gate, Duration::from_millis(300));

    present_blocked(&window);

    opening.join().unwrap();
    assert_eq!(seen(), vec!["lost gpu done=true".to_string()]);
}

#[test]
fn a_timeout_before_a_dropped_surface_ends_wins_over_the_drop_limit() {
    let harness = start(&[]);
    drawing(&harness, DRAW_MOD, AmmlBand::NORMAL, on_panicking);
    listen(&harness, SurfaceLost::ID, 1, DRAW_MOD, AmmlBand::NORMAL, on_lost);
    let window = bound();
    for _ in 0..2 {
        PANICS.store(1, Ordering::SeqCst);
        window.present();
        window.present();
    }
    let gate = window.block_queue();
    present_blocked(&window);
    PANICS.store(1, Ordering::SeqCst);
    present_blocked(&window);
    forget_seen();
    let held = device_references(window.device());

    let start = Instant::now();
    present_blocked(&window);
    let waited = start.elapsed();

    assert!(waited >= Duration::from_secs(2) && waited < Duration::from_secs(3), "{waited:?}");
    present_blocked(&window);
    assert_eq!(seen(), Vec::<String>::new(), "no SurfaceLost and no frame");
    assert_eq!(device_references(window.device()), held, "the objects are kept");
    assert!(!OverlayShared::global().is_bound());
    let log = loader_log(&harness, GPU_LINE);
    assert_eq!(log.matches(GPU_LINE).count(), 1, "{log}");
    assert!(!log.contains(DROP_LINE), "{log}");
    open_gate(&gate);
}

#[test]
fn a_resize_after_a_drawn_frame_works() {
    let harness = start(&[]);
    drawing(&harness, DRAW_MOD, AmmlBand::NORMAL, on_draw);
    listen(&harness, SwapChainResize::ID, 1, DRAW_MOD, AmmlBand::NORMAL, on_resize);
    let window = bound();
    let gate = window.block_queue();
    present_blocked(&window);
    let _marker = set_marker(&window);
    let opening = open_gate_after(&gate, Duration::from_millis(300));

    // The game's own wait is left out, so only the loader waits before the listeners.
    // SAFETY: the chain is live; 0 buffers and an unknown format keep what the chain has.
    let resized = unsafe {
        let size = SwapWindow::SIZE;
        window.chain.ResizeBuffers(0, size, size, DXGI_FORMAT_UNKNOWN, DXGI_SWAP_CHAIN_FLAG(0))
    };

    opening.join().unwrap();
    assert!(resized.is_ok(), "{resized:?}");
    assert_eq!(seen(), vec!["resize gpu done=true".to_string()]);
    let buffer = window.back_buffer();
    window.present();
    assert_eq!(window.pixel(&buffer), [255, 0, 0, 255]);
}

#[test]
fn a_resize_whose_gpu_wait_times_out_releases_nothing() {
    let harness = start(&[]);
    drawing(&harness, DRAW_MOD, AmmlBand::NORMAL, on_draw);
    listen(&harness, SwapChainResize::ID, 1, DRAW_MOD, AmmlBand::NORMAL, on_resize);
    listen(&harness, SurfaceLost::ID, 1, DRAW_MOD, AmmlBand::NORMAL, on_lost);
    let window = bound();
    let gate = window.block_queue();
    present_blocked(&window);
    let held = device_references(window.device());
    // The GPU goes on only after the loader has given up, so that DXGI's own resize can end.
    let opening = open_gate_after(&gate, Duration::from_secs(4));

    let start = Instant::now();
    // SAFETY: the chain is live; 0 buffers and an unknown format keep what the chain has.
    let resized = unsafe { window.chain.ResizeBuffers(0, 128, 128, DXGI_FORMAT_UNKNOWN, DXGI_SWAP_CHAIN_FLAG(0)) };
    let waited = start.elapsed();

    opening.join().unwrap();
    window.wait();
    assert!(resized.is_ok(), "the game's resize goes on: {resized:?}");
    assert!(waited >= Duration::from_secs(2) && waited < Duration::from_secs(8), "{waited:?}");
    assert_eq!(seen(), Vec::<String>::new(), "no resize event and no SurfaceLost");
    assert_eq!(device_references(window.device()), held, "the objects are kept");
    assert_eq!(prepare_d3d12().err(), Some(AmmlStatus::NOT_AVAILABLE));
    let log = loader_log(&harness, GPU_LINE);
    assert_eq!(log.matches(GPU_LINE).count(), 1, "{log}");
}

#[test]
fn a_resize_inside_frame_present_is_refused_on_d3d12() {
    let harness = start(&[]);
    let window = bound();
    CHAIN.store(window.chain.as_raw().expose_provenance(), Ordering::SeqCst);
    drawing(&harness, DRAW_MOD, AmmlBand::NORMAL, on_resizing);
    let buffer = window.back_buffer();

    window.present();

    assert_eq!(seen(), vec!["resize refused=true".to_string()]);
    assert_eq!(window.pixel(&buffer), [255, 0, 0, 255], "the frame is sent");
    drop(buffer);
    assert!(window.resize(128, 128).is_ok());
}

#[test]
fn shutdown_releases_after_the_gpu() {
    let harness = start(&[]);
    drawing(&harness, DRAW_MOD, AmmlBand::NORMAL, on_draw);
    let window = bound();
    let gate = window.block_queue();
    present_blocked(&window);
    let _marker = set_marker(&window);
    ModLoader::new(harness.state).shutdown_live(0);
    let held = device_references(window.device());
    let opening = open_gate_after(&gate, Duration::from_millis(300));

    present_blocked(&window);

    let done = gpu_reached_marker();
    opening.join().unwrap();
    assert!(done, "the loader released before the GPU was done");
    assert!(device_references(window.device()) < held);
}

#[test]
fn a_disable_from_inside_a_frame_does_not_count_toward_the_drop_limit() {
    let harness = start(&FOUR_MODS);
    drawing(&harness, DRAW_MOD, AmmlBand::NORMAL, on_disabling_each);
    drawing(&harness, OTHER_MOD, AmmlBand::LAST, on_panicking);
    NEXT.store(FOUR_MODS.len(), Ordering::SeqCst);
    let window = bound();
    NEXT.store(0, Ordering::SeqCst);

    for _ in 0..FOUR_MODS.len() {
        window.present();
    }

    assert_eq!(NEXT.load(Ordering::SeqCst), FOUR_MODS.len(), "each frame ran its listener");
    for index in 0..FOUR_MODS.len() {
        assert_eq!(phase(&harness, index), ModPhase::Disabled);
    }
    let buffer = window.back_buffer();
    window.present();
    assert!(OverlayShared::global().is_bound());
    assert_eq!(window.pixel(&buffer), [255, 0, 0, 255], "the overlay still draws");
    drop(buffer);

    // A frame a listener panicked in still counts.
    for _ in 0..3 {
        PANICS.store(1, Ordering::SeqCst);
        window.present();
        window.present();
    }
    assert!(!OverlayShared::global().is_bound());
}

#[test]
fn a_mod_whose_disable_was_skipped_is_not_unloaded() {
    let harness = start(&[("events", &[]), ("events-provider", &["provider"])]);
    drawing(&harness, DRAW_MOD, AmmlBand::NORMAL, on_draw);
    let window = bound();
    let loader = ModLoader::new(harness.state);
    loader.disable_one(1);
    let gate = window.block_queue();
    present_blocked(&window);
    loader.disable_one(0);
    assert_eq!(phase(&harness, 0), ModPhase::Failed);

    loader.unload_all();

    let mods = harness.mods();
    assert_eq!(EventsMod::lines_of(&mods, "events", "unload").len(), 0);
    assert_eq!(EventsMod::lines_of(&mods, "events-provider", "unload").len(), 1);
    assert_eq!(phase(&harness, 0), ModPhase::Failed);
    assert_eq!(phase(&harness, 1), ModPhase::Unloaded);
    open_gate(&gate);
}

#[test]
fn a_screenshot_in_flight_when_the_gpu_hangs_fails() {
    // The layer goes on before the loader makes a device.
    let window = D3d12Window::with_debug_layer();
    let harness = start(&ONE_MOD);
    drawing(&harness, DRAW_MOD, AmmlBand::NORMAL, on_draw);
    listen(&harness, ScreenshotWritten::ID, 1, OTHER_MOD, AmmlBand::NORMAL, on_written);
    window.submit();
    window.present();
    forget_seen();
    let gate = window.block_queue();
    let shot = |name: &str| {
        let path = harness.root.path().join(name);
        harness.state.capture().screenshot(OTHER_MOD, &path, AmmlShotLayers::WITH_OVERLAYS).unwrap()
    };
    let copied = shot("copied.png");
    present_blocked(&window);
    let waiting = shot("waiting.png");

    ModLoader::new(harness.state).disable_one(0);

    harness.state.owner_events().drain(harness.state.events());
    assert_eq!(seen(), vec![format!("written {copied} ok=0"), format!("written {waiting} ok=0")]);
    // The GPU still writes the copy: its buffer is kept.
    open_gate(&gate);
    window.wait();
    assert_eq!(window.debug_errors(), Vec::<String>::new());
}

#[test]
fn no_frame_is_submitted_once_the_overlay_is_off() {
    let harness = start(&ONE_MOD);
    drawing(&harness, DRAW_MOD, AmmlBand::NORMAL, on_too_slow);
    let window = bound();
    STARTED.store(false, Ordering::SeqCst);
    window.clear(&GREEN);
    let buffer = window.back_buffer();
    let disabling = disable_when_started();

    window.present();

    disabling.join().unwrap();
    assert_eq!(phase(&harness, 0), ModPhase::Failed, "the wait gave up on the open frame");
    assert_eq!(window.pixel(&buffer), [0, 255, 0, 255], "the frame was not sent");
}
