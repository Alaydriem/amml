use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use amml::{CaptureService, ModListener, OverlayService, OverlayShared};
use amml_abi::{
    AmmlApi, AmmlBand, AmmlCaptureRequest, AmmlD3d12Surface, AmmlDrawSurface, AmmlEventContext, AmmlEventHeader,
    AmmlOverlayTable, AmmlServices, AmmlShotLayers, AmmlStatus, EventCallbackFn, FramePresent, ScreenshotWritten,
};
use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_11_0;
use windows::Win32::Graphics::Direct3D12::{
    CLSID_D3D12DeviceFactory, D3D12_COMMAND_LIST_TYPE_DIRECT, D3D12_COMMAND_QUEUE_DESC, D3D12_CPU_DESCRIPTOR_HANDLE,
    D3D12_DEVICE_FACTORY_FLAG_DISALLOW_STORING_NEW_DEVICE_AS_SINGLETON, D3D12_HEAP_TYPE_DEFAULT, D3D12GetInterface,
    ID3D12CommandQueue, ID3D12Device, ID3D12DeviceFactory, ID3D12GraphicsCommandList,
};
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIAdapter, IDXGIFactory4};
use windows::Win32::UI::WindowsAndMessaging::{SWP_NOMOVE, SWP_NOZORDER, SetWindowPos};
use windows::core::Interface;

use crate::support::{D3d12Window, Harness, LogFile, SwapWindow, TestWindow};

// One line per thing a listener saw.
static SEEN: Mutex<Vec<String>> = Mutex::new(Vec::new());
// The overlay table of the loader, for the listeners.
static TABLE: AtomicUsize = AtomicUsize::new(0);
// Set while the drawing listeners ask for the list.
static ASK: AtomicBool = AtomicBool::new(true);
// The texture a drawing listener copies the back buffer into (a raw `ID3D12Resource` the test keeps), 0 for none.
static COPY_INTO: AtomicUsize = AtomicUsize::new(0);

const RED: [f32; 4] = [1.0, 0.0, 0.0, 1.0];
const GREEN: [f32; 4] = [0.0, 1.0, 0.0, 1.0];
const BLUE: [f32; 4] = [0.0, 0.0, 1.0, 1.0];
const WARNING: &str = "mod draws with D3D11 only";
const EMPTY: &str = "0x0 wrapped=0 epoch=0 device=false context=false target=false back_buffer=false";

fn seen() -> Vec<String> {
    SEEN.lock().unwrap().clone()
}

fn note(line: String) {
    SEEN.lock().unwrap().push(line);
}

fn forget_seen() {
    SEEN.lock().unwrap().clear();
}

fn lines(prefix: &str) -> Vec<String> {
    seen().into_iter().filter(|line| line.starts_with(prefix)).collect()
}

fn table() -> &'static AmmlOverlayTable {
    let table = TABLE.load(Ordering::SeqCst);
    // SAFETY: the test stored the loader's overlay table, which lives for the process.
    unsafe { &*std::ptr::with_exposed_provenance::<AmmlOverlayTable>(table) }
}

// The surface of a `FramePresent`.
fn surface<'a>(event: *mut AmmlEventHeader) -> &'a AmmlDrawSurface {
    // SAFETY: the loader raises `overlay.frame_present` with a live `FramePresent`.
    unsafe { &(*event.cast::<FramePresent>()).surface }
}

fn describe(surface: &AmmlDrawSurface) -> String {
    format!(
        "{}x{} wrapped={} epoch={} device={} context={} target={} back_buffer={}",
        surface.width,
        surface.height,
        surface.wrapped,
        surface.device_epoch,
        !surface.device.is_null(),
        !surface.context.is_null(),
        !surface.target.is_null(),
        !surface.back_buffer.is_null()
    )
}

fn prepare_d3d12() -> Result<AmmlD3d12Surface, AmmlStatus> {
    let prepare = table().prepare_d3d12.unwrap();
    let mut out = std::mem::MaybeUninit::<AmmlD3d12Surface>::zeroed();
    // SAFETY: `out` is writable for the call.
    let status = unsafe { prepare(out.as_mut_ptr()) };
    // SAFETY: all zero bytes are a valid surface, and the loader writes a whole one on `OK`.
    if status == AmmlStatus::OK { Ok(unsafe { out.assume_init() }) } else { Err(status) }
}

fn copy_d3d12(dest: *mut c_void) -> AmmlStatus {
    // SAFETY: `dest` is a live texture of the test, or not read because the call is refused.
    unsafe { (table().copy_back_buffer_d3d12.unwrap())(dest) }
}

// The status of `prepare_surface`.
fn prepare_surface() -> i32 {
    let mut out = std::mem::MaybeUninit::<AmmlDrawSurface>::zeroed();
    // SAFETY: `out` is writable for the call.
    unsafe { (table().prepare_surface.unwrap())(out.as_mut_ptr()) }.0
}

// Asks for the list while `ASK` is set and clears the back buffer to `colour`.
fn draw(name: &str, colour: &[f32; 4]) {
    if !ASK.load(Ordering::SeqCst) {
        return;
    }
    let made = match prepare_d3d12() {
        Ok(made) => made,
        Err(status) => {
            note(format!("{name} status={}", status.0));
            return;
        }
    };
    // SAFETY: a D3D12 surface lends a live `ID3D12GraphicsCommandList` for the listener call.
    let list = unsafe { ID3D12GraphicsCommandList::from_raw_borrowed(&made.list) }.unwrap();
    let target = D3D12_CPU_DESCRIPTOR_HANDLE { ptr: made.target };
    // SAFETY: the list is open and the view is of the back buffer in the render target state.
    unsafe { list.ClearRenderTargetView(target, colour, None) };
    note(format!(
        "{name} status=0 size={}x{} epoch={} frame={} unfinished={} device={}",
        made.width,
        made.height,
        made.device_epoch,
        made.frame,
        made.completed < made.frame,
        !made.device.is_null()
    ));
    let dest = COPY_INTO.load(Ordering::SeqCst);
    if dest != 0 {
        note(format!("{name} copy={}", copy_d3d12(std::ptr::with_exposed_provenance_mut(dest)).0));
    }
}

unsafe extern "C" fn on_red(event: *mut AmmlEventHeader, _: *const AmmlEventContext, _: *mut c_void) -> AmmlStatus {
    note(format!("event red {}", describe(surface(event))));
    draw("red", &RED);
    AmmlStatus::OK
}

unsafe extern "C" fn on_blue(_: *mut AmmlEventHeader, _: *const AmmlEventContext, _: *mut c_void) -> AmmlStatus {
    draw("blue", &BLUE);
    AmmlStatus::OK
}

unsafe extern "C" fn on_old(event: *mut AmmlEventHeader, _: *const AmmlEventContext, user: *mut c_void) -> AmmlStatus {
    note(format!("old {} {}", user as usize, describe(surface(event))));
    AmmlStatus::OK
}

unsafe extern "C" fn on_d3d11_calls(
    _: *mut AmmlEventHeader,
    _: *const AmmlEventContext,
    user: *mut c_void,
) -> AmmlStatus {
    let prepared = prepare_surface();
    // SAFETY: a call with no D3D11 surface does not use the pointer.
    let copied = unsafe { (table().copy_back_buffer)(std::ptr::dangling_mut()) };
    note(format!("calls {} prepare={prepared} copy={}", user as usize, copied.0));
    AmmlStatus::OK
}

unsafe extern "C" fn on_asking_on_demand(
    event: *mut AmmlEventHeader,
    _: *const AmmlEventContext,
    _: *mut c_void,
) -> AmmlStatus {
    note(format!("event {}", describe(surface(event))));
    if ASK.load(Ordering::SeqCst) {
        let d3d12 = prepare_d3d12().err().map_or(0, |status| status.0);
        let copy = copy_d3d12(std::ptr::dangling_mut()).0;
        note(format!("asked prepare={} d3d12={d3d12} copy={copy}", prepare_surface()));
    }
    AmmlStatus::OK
}

unsafe extern "C" fn on_written(event: *mut AmmlEventHeader, _: *const AmmlEventContext, _: *mut c_void) -> AmmlStatus {
    // SAFETY: the loader raises `overlay.screenshot_written` with a `ScreenshotWritten`.
    let written = unsafe { &*event.cast::<ScreenshotWritten>() };
    note(format!("written {} ok={}", written.id, written.ok));
    AmmlStatus::OK
}

// A loader with the overlay installed, the gate open, the overlay table kept for the listeners and the written
// screenshots recorded for mod 1.
fn start() -> Harness {
    let harness = Harness::start();
    assert!(OverlayService::install(harness.state));
    // SAFETY: the loader's tables live for the process.
    let services = unsafe { AmmlApi::services(harness.state.api()) }.unwrap();
    // SAFETY: as above.
    let overlay = unsafe { AmmlServices::overlay(services) }.unwrap();
    TABLE.store(overlay.expose_provenance(), Ordering::SeqCst);
    listen(&harness, "overlay.screenshot_written", 1, 1, AmmlBand::NORMAL, on_written);
    harness.state.events().gate().open();
    harness
}

fn listen(harness: &Harness, event: &str, version: u32, owner: usize, band: AmmlBand, callback: EventCallbackFn) {
    let listener = ModListener { owner, callback, user: owner };
    harness.state.events().listen(event, version, band, listener).unwrap();
}

fn present_listener(harness: &Harness, version: u32, owner: usize, band: AmmlBand, callback: EventCallbackFn) {
    listen(harness, "overlay.frame_present", version, owner, band, callback);
}

// A D3D12 window whose queue the loader has seen and whose chain it has bound.
fn bound(window: D3d12Window) -> D3d12Window {
    window.submit();
    window.present();
    forget_seen();
    window
}

fn d3d11_surface(epoch: u64) -> String {
    let size = SwapWindow::SIZE;
    format!("{size}x{size} wrapped=0 epoch={epoch} device=true context=false target=false back_buffer=false")
}

fn d3d12_surface(epoch: u64) -> String {
    let size = SwapWindow::SIZE;
    format!("{size}x{size} wrapped=1 epoch={epoch} device=false context=false target=false back_buffer=false")
}

fn drawn(name: &str, epoch: u64, frame: u64) -> String {
    let size = SwapWindow::SIZE;
    format!("{name} status=0 size={size}x{size} epoch={epoch} frame={frame} unfinished=true device=true")
}

fn warnings(harness: &Harness) -> Vec<String> {
    let text = std::fs::read_to_string(harness.logs().join("loader.log")).unwrap_or_default();
    text.lines().filter(|line| line.contains(WARNING)).map(str::to_string).collect()
}

fn shot(harness: &Harness, name: &str, layers: AmmlShotLayers) -> (u64, PathBuf) {
    let path = harness.root.path().join(name);
    (harness.state.capture().screenshot(1, &path, layers).unwrap(), path)
}

// Presents with `present` until `done` holds, raising the queued screenshot events after each; at most 10 s.
fn present_until(harness: &Harness, mut present: impl FnMut(), mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !done() {
        assert!(Instant::now() < deadline, "timed out: {:?}", seen());
        present();
        harness.state.owner_events().drain(harness.state.events());
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn written(id: u64) -> impl Fn() -> bool {
    move || seen().iter().any(|line| *line == format!("written {id} ok=1"))
}

fn png_first_pixel(path: &Path) -> [u8; 3] {
    let decoder = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(path).unwrap()));
    let mut reader = decoder.read_info().unwrap();
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    reader.next_frame(&mut pixels).unwrap();
    [pixels[0], pixels[1], pixels[2]]
}

fn stream(harness: &Harness, every_nth_present: u32) -> u64 {
    let request = AmmlCaptureRequest {
        size: AmmlCaptureRequest::SIZE_V1,
        layers: AmmlShotLayers::WITH_OVERLAYS,
        ring: 2,
        _reserved: 0,
        every_nth_present,
        max_width: 0,
        max_height: 0,
    };
    harness.state.capture().open_capture(1, &request).unwrap()
}

// A queue of a WARP device apart from the one the adapter shares: a device factory that does not keep its device as
// the adapter's one gives a second device object. The error of a Windows that has no such factory.
fn independent_queue() -> windows::core::Result<(ID3D12Device, ID3D12CommandQueue)> {
    let mut factory: Option<ID3D12DeviceFactory> = None;
    // SAFETY: the class id is a constant and the out pointer a local.
    unsafe { D3D12GetInterface(&CLSID_D3D12DeviceFactory, &mut factory) }?;
    let factory = factory.ok_or_else(windows::core::Error::empty)?;
    // SAFETY: the factory is live.
    unsafe { factory.SetFlags(D3D12_DEVICE_FACTORY_FLAG_DISALLOW_STORING_NEW_DEVICE_AS_SINGLETON) }?;
    // SAFETY: a factory takes no input.
    let dxgi: IDXGIFactory4 = unsafe { CreateDXGIFactory1() }?;
    // SAFETY: the factory is live.
    let adapter: IDXGIAdapter = unsafe { dxgi.EnumWarpAdapter() }?;
    let mut device: Option<ID3D12Device> = None;
    // SAFETY: the adapter is live and the out pointer a local.
    unsafe { factory.CreateDevice(&adapter, D3D_FEATURE_LEVEL_11_0, &mut device) }?;
    let device = device.ok_or_else(windows::core::Error::empty)?;
    let desc = D3D12_COMMAND_QUEUE_DESC { Type: D3D12_COMMAND_LIST_TYPE_DIRECT, ..Default::default() };
    // SAFETY: `desc` lives for the call.
    let queue = unsafe { device.CreateCommandQueue(&desc) }?;
    Ok((device, queue))
}

#[test]
fn a_d3d12_chain_lends_a_list_to_a_version_3_listener() {
    let window = D3d12Window::with_debug_layer();
    let harness = start();
    present_listener(&harness, FramePresent::D3D12_VERSION, 0, AmmlBand::NORMAL, on_red);
    ASK.store(false, Ordering::SeqCst);
    let window = bound(window);
    let copy = window.texture(SwapWindow::SIZE, D3D12_HEAP_TYPE_DEFAULT);
    COPY_INTO.store(copy.as_raw().expose_provenance(), Ordering::SeqCst);
    let buffer = window.back_buffer();
    let held = D3d12Window::references(&buffer);
    ASK.store(true, Ordering::SeqCst);

    window.present();

    assert_eq!(
        seen(),
        vec![format!("event red {}", d3d12_surface(1)), drawn("red", 1, 1), format!("red copy={}", AmmlStatus::OK.0)]
    );
    assert_eq!(D3d12Window::references(&buffer), held);
    assert_eq!(window.pixel(&buffer), [255, 0, 0, 255]);
    assert_eq!(window.pixel_of_copy(&copy), [255, 0, 0, 255]);
    window.wait();
    assert_eq!(window.debug_errors(), Vec::<String>::new());
}

#[test]
fn older_listeners_get_an_empty_surface_and_one_warning_for_each_bind() {
    let harness = start();
    present_listener(&harness, 1, 2, AmmlBand::NORMAL, on_old);
    present_listener(&harness, FramePresent::ON_DEMAND_VERSION, 3, AmmlBand::NORMAL, on_old);
    present_listener(&harness, FramePresent::D3D12_VERSION, 0, AmmlBand::LAST, on_red);
    let window = bound(D3d12Window::new());

    window.present();
    window.present();

    assert_eq!(lines("old 2"), vec![format!("old 2 {EMPTY}"), format!("old 2 {EMPTY}")]);
    assert_eq!(lines("old 3"), vec![format!("old 3 {EMPTY}"), format!("old 3 {EMPTY}")]);
    let events = lines("event red");
    assert_eq!(events, vec![format!("event red {}", d3d12_surface(1)); 2]);
    LogFile::wait_for(&harness.logs().join("loader.log"), WARNING);
    let first = warnings(&harness);
    assert_eq!(first.len(), 2, "{first:?}");
    assert!(first.iter().all(|line| line.contains("\"mod_name\"")), "{first:?}");
    assert!(first[0].contains("\"listener_version\":1"), "{first:?}");
    assert!(first[1].contains("\"listener_version\":2"), "{first:?}");

    window.wait();
    let window = window.rebuild();
    window.submit();
    window.present();
    window.present();
    LogFile::wait_for(&harness.logs().join("loader.log"), "device_epoch\":2");

    assert_eq!(warnings(&harness).len(), 4, "{:?}", warnings(&harness));
}

#[test]
fn a_d3d11_chain_treats_version_3_as_version_2() {
    let harness = start();
    present_listener(&harness, FramePresent::D3D12_VERSION, 0, AmmlBand::NORMAL, on_asking_on_demand);
    let window = SwapWindow::new();
    ASK.store(false, Ordering::SeqCst);
    window.present();
    let counted = OverlayService::surface_counts();

    window.present();
    assert_eq!(OverlayService::surface_counts(), counted);
    ASK.store(true, Ordering::SeqCst);
    window.present();

    assert_eq!(lines("event"), vec![format!("event {}", d3d11_surface(1)); 3]);
    let not_ready = AmmlStatus::NOT_READY.0;
    assert_eq!(lines("asked"), vec![format!("asked prepare={} d3d12={not_ready} copy={not_ready}", AmmlStatus::OK.0)]);
    assert_eq!(OverlayService::surface_counts().made, counted.made + 1);
}

#[test]
fn the_path_changes_with_a_new_chain() {
    let harness = start();
    present_listener(&harness, FramePresent::D3D12_VERSION, 0, AmmlBand::NORMAL, on_red);
    let window = bound(D3d12Window::new());
    window.present();
    assert_eq!(lines("red"), vec![drawn("red", 1, 2)]);

    window.wait();
    forget_seen();
    let window = SwapWindow::attach(window.into_window());
    window.present();

    assert_eq!(
        seen(),
        vec![format!("event red {}", d3d11_surface(2)), format!("red status={}", AmmlStatus::NOT_READY.0)]
    );

    let window = bound(D3d12Window::on_window(window.into_window()));
    window.present();

    assert_eq!(seen(), vec![format!("event red {}", d3d12_surface(3)), drawn("red", 3, 1)]);
}

#[test]
fn a_frame_with_nothing_to_draw_opens_no_list() {
    let harness = start();
    present_listener(&harness, FramePresent::D3D12_VERSION, 0, AmmlBand::NORMAL, on_red);
    ASK.store(false, Ordering::SeqCst);
    let window = bound(D3d12Window::new());
    let counted = OverlayService::surface_counts();

    window.present();
    window.present();
    stream(&harness, 1000);
    window.present();
    window.present();

    assert_eq!(OverlayService::surface_counts(), counted);
    ASK.store(true, Ordering::SeqCst);
    window.present();
    // The first list of the session: no frame before it was submitted.
    assert_eq!(lines("red"), vec![drawn("red", 1, 1)]);
}

#[test]
fn all_listeners_and_captures_share_one_submit() {
    let harness = start();
    present_listener(&harness, FramePresent::D3D12_VERSION, 0, AmmlBand::NORMAL, on_red);
    present_listener(&harness, FramePresent::D3D12_VERSION, 2, AmmlBand::LAST, on_blue);
    ASK.store(false, Ordering::SeqCst);
    let window = bound(D3d12Window::new());
    let (game, _) = shot(&harness, "game.png", AmmlShotLayers::GAME_ONLY);
    let (with, _) = shot(&harness, "with.png", AmmlShotLayers::WITH_OVERLAYS);
    ASK.store(true, Ordering::SeqCst);

    window.present();
    window.present();

    assert_eq!(lines("red"), vec![drawn("red", 1, 1), drawn("red", 1, 2)]);
    assert_eq!(lines("blue"), vec![drawn("blue", 1, 1), drawn("blue", 1, 2)]);
    present_until(&harness, || window.present(), || written(game)() && written(with)());
}

#[test]
fn game_only_and_with_overlays_differ_on_d3d12() {
    let window = D3d12Window::with_debug_layer();
    let harness = start();
    present_listener(&harness, FramePresent::D3D12_VERSION, 0, AmmlBand::NORMAL, on_red);
    present_listener(&harness, FramePresent::D3D12_VERSION, 2, AmmlBand::LAST, on_blue);
    let window = bound(window);
    let (game, game_path) = shot(&harness, "game.png", AmmlShotLayers::GAME_ONLY);
    let (with, with_path) = shot(&harness, "with.png", AmmlShotLayers::WITH_OVERLAYS);

    let present = || {
        window.clear(&GREEN);
        window.present();
    };
    present_until(&harness, present, || written(game)() && written(with)());

    assert_eq!(png_first_pixel(&game_path), [0, 255, 0]);
    // After the NORMAL band (red) and before LAST (blue).
    assert_eq!(png_first_pixel(&with_path), [255, 0, 0]);
    window.wait();
    assert_eq!(window.debug_errors(), Vec::<String>::new());
}

#[test]
fn a_queue_of_another_device_is_not_used() {
    let harness = start();
    present_listener(&harness, FramePresent::D3D12_VERSION, 0, AmmlBand::NORMAL, on_red);
    let (other_device, other_queue) = match independent_queue() {
        Ok(made) => made,
        Err(error) => {
            eprintln!("not run: this Windows gives no second WARP device: {error}");
            return;
        }
    };
    let window = D3d12Window::new();
    assert_ne!(&other_device, window.device());
    OverlayShared::global().offer_queue(other_queue.as_raw());

    window.present();

    assert_eq!(seen(), vec![format!("event red {EMPTY}"), format!("red status={}", AmmlStatus::NOT_READY.0)]);
    LogFile::wait_for(&harness.logs().join("loader.log"), "drops a kept queue of another device");
    forget_seen();
    window.submit();
    window.present();
    assert_eq!(lines("red"), vec![drawn("red", 1, 1)]);
}

#[test]
fn a_minimised_window_opens_no_list_and_its_screenshot_fails() {
    let harness = start();
    present_listener(&harness, FramePresent::D3D12_VERSION, 0, AmmlBand::NORMAL, on_red);
    let window = bound(D3d12Window::on_window(TestWindow::new(200, 100)));
    // SAFETY: the window is live.
    unsafe { SetWindowPos(window.hwnd(), None, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOZORDER) }.unwrap();
    window.resize(0, 0).unwrap();
    forget_seen();
    let counted = OverlayService::surface_counts();
    let (id, _) = shot(&harness, "never.png", AmmlShotLayers::WITH_OVERLAYS);

    for _ in 0..CaptureService::SHOT_PRESENTS {
        window.present();
    }
    harness.state.owner_events().drain(harness.state.events());

    assert_eq!(OverlayService::surface_counts(), counted, "{:?}", seen());
    assert_eq!(lines("written"), vec![format!("written {id} ok=0")]);
}

#[test]
fn prepare_surface_is_not_ready_on_d3d12() {
    let harness = start();
    present_listener(&harness, 1, 2, AmmlBand::NORMAL, on_d3d11_calls);
    present_listener(&harness, FramePresent::D3D12_VERSION, 3, AmmlBand::LAST, on_d3d11_calls);
    let window = bound(D3d12Window::new());

    window.present();

    let not_ready = AmmlStatus::NOT_READY.0;
    assert_eq!(
        seen(),
        vec![
            format!("calls 2 prepare={not_ready} copy={not_ready}"),
            format!("calls 3 prepare={not_ready} copy={not_ready}")
        ]
    );
}
