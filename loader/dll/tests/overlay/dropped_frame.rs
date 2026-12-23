use std::ffi::c_void;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use amml::{FrameRing, ModListener, OverlayService, OverlayShared, TextureAdapter, TextureCalls};
use amml_abi::{
    AmmlApi, AmmlBand, AmmlCaptureRequest, AmmlD3d12Surface, AmmlEvent, AmmlEventContext, AmmlEventHeader,
    AmmlOverlayTable, AmmlServices, AmmlShotLayers, AmmlStatus, AmmlSurfaceLoss, EventCallbackFn, FramePresent,
    RenderDeviceReset, ScreenshotWritten, SurfaceLost,
};
use amml_runtime::{TextureKey, TextureRefusal};
use windows::Win32::Graphics::Direct3D12::{D3D12_CPU_DESCRIPTOR_HANDLE, ID3D12GraphicsCommandList};
use windows::Win32::Graphics::Dxgi::DXGI_PRESENT_DO_NOT_WAIT;
use windows::core::{IUnknown, Interface};

use crate::support::{D3d12Window, Harness, LogFile};

// One line per thing a listener saw.
static SEEN: Mutex<Vec<String>> = Mutex::new(Vec::new());
// The overlay table of the loader, for the listeners.
static TABLE: AtomicUsize = AtomicUsize::new(0);
// The presents on which the panicking listener panics, counted down.
static PANICS: AtomicU32 = AtomicU32::new(0);
// The presents on which the closing listener closes the list, counted down.
static CLOSES: AtomicU32 = AtomicU32::new(0);

const RED: [f32; 4] = [1.0, 0.0, 0.0, 1.0];
const GREEN: [f32; 4] = [0.0, 1.0, 0.0, 1.0];
const BLUE: [f32; 4] = [0.0, 0.0, 1.0, 1.0];
const RED_MOD: usize = 0;
const OTHER_MOD: usize = 2;
const DROP_LINE: &str = "the overlay is off for this session";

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

// Asks for the list and clears the back buffer to `colour`; gives the list.
fn draw(name: &str, colour: &[f32; 4]) -> Option<ID3D12GraphicsCommandList> {
    let made = match prepare_d3d12() {
        Ok(made) => made,
        Err(status) => {
            note(format!("{name} status={}", status.0));
            return None;
        }
    };
    // SAFETY: a D3D12 surface lends a live `ID3D12GraphicsCommandList` for the listener call.
    let list = unsafe { ID3D12GraphicsCommandList::from_raw_borrowed(&made.list) }.unwrap().clone();
    // SAFETY: the list is open and the view is of the back buffer in the render target state.
    unsafe { list.ClearRenderTargetView(D3D12_CPU_DESCRIPTOR_HANDLE { ptr: made.target }, colour, None) };
    note(format!("{name} drew epoch={} frame={}", made.device_epoch, made.frame));
    Some(list)
}

fn count_down(count: &AtomicU32) -> bool {
    count.fetch_update(Ordering::SeqCst, Ordering::SeqCst, |left| left.checked_sub(1)).is_ok()
}

unsafe extern "C" fn on_red(_: *mut AmmlEventHeader, _: *const AmmlEventContext, _: *mut c_void) -> AmmlStatus {
    draw("red", &RED);
    AmmlStatus::OK
}

unsafe extern "C" fn on_panicking(_: *mut AmmlEventHeader, _: *const AmmlEventContext, _: *mut c_void) -> AmmlStatus {
    draw("blue", &BLUE);
    if count_down(&PANICS) { AmmlStatus::PANICKED } else { AmmlStatus::OK }
}

// Asks for the list; when it is refused, asks for a copy too and notes what that gave.
unsafe extern "C" fn on_after_panic(_: *mut AmmlEventHeader, _: *const AmmlEventContext, _: *mut c_void) -> AmmlStatus {
    if draw("red", &RED).is_none() {
        // SAFETY: the pointer is not read when the call is refused, which it is with no list to lend.
        let copied = unsafe { table().copy_back_buffer_d3d12.unwrap()(std::ptr::dangling_mut()) };
        note(format!("copy={}", copied.0));
    }
    AmmlStatus::OK
}

unsafe extern "C" fn on_closing(_: *mut AmmlEventHeader, _: *const AmmlEventContext, _: *mut c_void) -> AmmlStatus {
    if let Some(list) = draw("blue", &BLUE)
        && count_down(&CLOSES)
    {
        // SAFETY: the list is open; closing it is the fault under test.
        unsafe { list.Close() }.unwrap();
    }
    AmmlStatus::OK
}

unsafe extern "C" fn on_lost(event: *mut AmmlEventHeader, _: *const AmmlEventContext, user: *mut c_void) -> AmmlStatus {
    // SAFETY: the loader raises `overlay.surface_lost` with a `SurfaceLost`.
    let lost = unsafe { &*event.cast::<SurfaceLost>() };
    note(format!("lost {} reason={} epoch={}", user as usize, lost.reason.0, lost.device_epoch));
    AmmlStatus::OK
}

unsafe extern "C" fn on_reset(event: *mut AmmlEventHeader, _: *const AmmlEventContext, _: *mut c_void) -> AmmlStatus {
    // SAFETY: the loader raises `overlay.render_device_reset` with a `RenderDeviceReset`.
    let reset = unsafe { &*event.cast::<RenderDeviceReset>() };
    note(format!("reset epoch={}", reset.device_epoch));
    AmmlStatus::OK
}

unsafe extern "C" fn on_written(event: *mut AmmlEventHeader, _: *const AmmlEventContext, _: *mut c_void) -> AmmlStatus {
    // SAFETY: the loader raises `overlay.screenshot_written` with a `ScreenshotWritten`.
    let written = unsafe { &*event.cast::<ScreenshotWritten>() };
    note(format!("written {} ok={}", written.id, written.ok));
    AmmlStatus::OK
}

fn listen(harness: &Harness, event: &str, version: u32, owner: usize, band: AmmlBand, callback: EventCallbackFn) {
    let listener = ModListener { owner, callback, user: owner };
    harness.state.events().listen(event, version, band, listener).unwrap();
}

fn drawing(harness: &Harness, owner: usize, band: AmmlBand, callback: EventCallbackFn) {
    listen(harness, FramePresent::ID, FramePresent::D3D12_VERSION, owner, band, callback);
}

// A loader with the overlay installed, the gate open and the surface events of both mods recorded.
fn start() -> Harness {
    let harness = Harness::start();
    assert!(OverlayService::install(harness.state));
    // SAFETY: the loader's tables live for the process.
    let services = unsafe { AmmlApi::services(harness.state.api()) }.unwrap();
    // SAFETY: as above.
    let overlay = unsafe { AmmlServices::overlay(services) }.unwrap();
    TABLE.store(overlay.expose_provenance(), Ordering::SeqCst);
    for owner in [RED_MOD, OTHER_MOD] {
        listen(&harness, SurfaceLost::ID, 1, owner, AmmlBand::NORMAL, on_lost);
    }
    listen(&harness, RenderDeviceReset::ID, 1, RED_MOD, AmmlBand::NORMAL, on_reset);
    listen(&harness, ScreenshotWritten::ID, 1, 1, AmmlBand::NORMAL, on_written);
    harness.state.events().gate().open();
    harness
}

// A D3D12 window whose queue the loader has seen and whose chain it has bound.
fn bound() -> D3d12Window {
    let window = D3d12Window::new();
    window.submit();
    window.present();
    forget_seen();
    window
}

fn lost(epoch: u64) -> [String; 2] {
    let reason = AmmlSurfaceLoss::FRAME_DROPPED.0;
    [RED_MOD, OTHER_MOD].map(|owner| format!("lost {owner} reason={reason} epoch={epoch}"))
}

// The loss of `epoch` for each mod, as a changed device.
fn changed(epoch: u64) -> [String; 2] {
    let reason = AmmlSurfaceLoss::DEVICE_CHANGED.0;
    [RED_MOD, OTHER_MOD].map(|owner| format!("lost {owner} reason={reason} epoch={epoch}"))
}

fn references<T: Interface>(object: &T) -> u32 {
    let unknown: IUnknown = object.cast().unwrap();
    // SAFETY: the object is live, and the reference added is released at once.
    unsafe {
        (unknown.vtable().AddRef)(unknown.as_raw());
        (unknown.vtable().Release)(unknown.as_raw())
    }
}

fn losses() -> Vec<String> {
    seen().into_iter().filter(|line| line.starts_with("lost")).collect()
}

// What a present after a dropped frame shows: the loss for each mod, the new device and the drawing of both.
fn made_again(epoch: u64) -> Vec<String> {
    let mut all = lost(epoch).to_vec();
    all.push(format!("reset epoch={}", epoch + 1));
    all.push(format!("red drew epoch={} frame=1", epoch + 1));
    all.push(format!("blue drew epoch={} frame=1", epoch + 1));
    all
}

fn shot(harness: &Harness, name: &str, layers: AmmlShotLayers) -> u64 {
    let path: PathBuf = harness.root.path().join(name);
    harness.state.capture().screenshot(1, &path, layers).unwrap()
}

fn present_until(harness: &Harness, window: &D3d12Window, line: &str) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !seen().iter().any(|seen| seen == line) {
        assert!(Instant::now() < deadline, "timed out: {:?}", seen());
        window.present();
        harness.state.owner_events().drain(harness.state.events());
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn dropped_frame_a_panicking_listener_drops_the_frame_for_all() {
    // The layer goes on before the loader makes a device.
    let window = D3d12Window::with_debug_layer();
    let harness = start();
    drawing(&harness, RED_MOD, AmmlBand::NORMAL, on_red);
    drawing(&harness, OTHER_MOD, AmmlBand::LAST, on_panicking);
    window.submit();
    window.present();
    forget_seen();
    window.clear(&GREEN);
    let buffer = window.back_buffer();
    PANICS.store(1, Ordering::SeqCst);

    window.present();

    assert_eq!(seen(), vec!["red drew epoch=1 frame=2".to_string(), "blue drew epoch=1 frame=2".to_string()]);
    assert_eq!(window.pixel(&buffer), [0, 255, 0, 255]);
    drop(buffer);
    forget_seen();
    let buffer = window.back_buffer();

    window.present();

    assert_eq!(seen(), made_again(1));
    assert_eq!(window.pixel(&buffer), [0, 0, 255, 255]);
    window.wait();
    assert_eq!(window.debug_errors(), Vec::<String>::new());
}

#[test]
fn dropped_frame_after_a_panic_the_list_is_not_lent_again() {
    let harness = start();
    drawing(&harness, OTHER_MOD, AmmlBand::NORMAL, on_panicking);
    drawing(&harness, RED_MOD, AmmlBand::LAST, on_after_panic);
    let window = bound();
    PANICS.store(1, Ordering::SeqCst);

    window.present();

    let not_ready = AmmlStatus::NOT_READY.0;
    assert_eq!(
        seen(),
        vec!["blue drew epoch=1 frame=2".to_string(), format!("red status={not_ready}"), format!("copy={not_ready}")]
    );
    forget_seen();

    window.present();

    assert!(seen().contains(&"red drew epoch=2 frame=1".to_string()), "{:?}", seen());
}

#[test]
fn dropped_frame_a_list_that_cannot_be_closed() {
    let harness = start();
    drawing(&harness, RED_MOD, AmmlBand::NORMAL, on_red);
    drawing(&harness, OTHER_MOD, AmmlBand::LAST, on_closing);
    let window = bound();
    window.clear(&GREEN);
    let buffer = window.back_buffer();
    CLOSES.store(1, Ordering::SeqCst);

    window.present();

    assert_eq!(window.pixel(&buffer), [0, 255, 0, 255]);
    drop(buffer);
    forget_seen();

    window.present();

    assert_eq!(seen(), made_again(1));
}

#[test]
fn dropped_frame_the_captures_of_it_fail_and_earlier_ones_do_not() {
    let harness = start();
    drawing(&harness, RED_MOD, AmmlBand::NORMAL, on_red);
    drawing(&harness, OTHER_MOD, AmmlBand::LAST, on_panicking);
    let window = bound();
    // The GPU does not finish the earlier frame before the next one is dropped.
    let gate = window.block_queue();
    let earlier = shot(&harness, "earlier.png", AmmlShotLayers::GAME_ONLY);
    window.present();
    let game = shot(&harness, "game.png", AmmlShotLayers::GAME_ONLY);
    let with = shot(&harness, "with.png", AmmlShotLayers::WITH_OVERLAYS);
    PANICS.store(1, Ordering::SeqCst);
    window.present();
    harness.state.owner_events().drain(harness.state.events());
    let failed: Vec<String> = seen().into_iter().filter(|line| line.starts_with("written")).collect();
    assert_eq!(failed, vec![format!("written {game} ok=0"), format!("written {with} ok=0")]);
    // SAFETY: the fence is live.
    unsafe { gate.Signal(1) }.unwrap();

    present_until(&harness, &window, &format!("written {earlier} ok=1"));
}

#[test]
fn dropped_frame_keeps_chain_window_and_queue() {
    let harness = start();
    drawing(&harness, RED_MOD, AmmlBand::NORMAL, on_red);
    drawing(&harness, OTHER_MOD, AmmlBand::LAST, on_panicking);
    let window = bound();
    PANICS.store(1, Ordering::SeqCst);
    window.present();
    forget_seen();

    // No submit of the game in between: the surface comes from the kept queue.
    window.present();

    assert_eq!(seen(), made_again(1));
    assert!(OverlayShared::global().is_bound());
    assert_eq!(OverlayShared::global().queue().get(), Some(window.queue.clone()));
    let log = LogFile::wait_for(&harness.logs().join("loader.log"), "device_epoch\":2");
    assert_eq!(log.matches("overlay bound").count(), 1, "{log}");
}

// The texture adapter with a book only: nothing here calls the game.
fn texture(harness: &Harness) -> (&'static TextureAdapter, TextureKey) {
    let calls = TextureCalls {
        resource_location_ctor: 1,
        image_buffer_ctor: 1,
        image_buffer_words: 6,
        buffer_deleter: 0,
        buffer_data: 8,
        buffer_size: 16,
        upload: 1,
        group_get: 1,
        unload: 1,
        group_base: 0x18,
        get_texture_group_slot: 1,
        context_get_texture_slot: 1,
    };
    assert!(TextureAdapter::install_with(harness.state, calls));
    let adapter = TextureAdapter::get().unwrap();
    let key = adapter.book().upload(RED_MOD, 1, 1, &[0; 4]).unwrap();
    (adapter, key)
}

#[test]
fn dropped_frame_does_not_reset_the_world_adapters() {
    let harness = start();
    let (adapter, key) = texture(&harness);
    drawing(&harness, RED_MOD, AmmlBand::NORMAL, on_red);
    drawing(&harness, OTHER_MOD, AmmlBand::LAST, on_panicking);
    let window = bound();
    PANICS.store(1, Ordering::SeqCst);
    window.present();
    forget_seen();

    window.present();

    assert_eq!(seen(), made_again(1));
    assert!(adapter.book().drawable(key).is_ok(), "the texture stays");
}

#[test]
fn dropped_frame_a_surface_loss_from_a_new_device_still_resets_the_adapters() {
    let harness = start();
    let (adapter, key) = texture(&harness);
    drawing(&harness, RED_MOD, AmmlBand::NORMAL, on_red);
    let window = bound();
    window.present();
    window.wait();
    window.remove_device();

    window.present();

    assert_eq!(adapter.book().drawable(key), Err(TextureRefusal::Stale));
}

#[test]
fn dropped_frame_three_of_them_switch_the_overlay_off_with_one_line() {
    let harness = start();
    drawing(&harness, RED_MOD, AmmlBand::NORMAL, on_red);
    drawing(&harness, OTHER_MOD, AmmlBand::LAST, on_panicking);
    let window = bound();
    PANICS.store(3, Ordering::SeqCst);
    window.present();
    window.present();
    assert_eq!(losses(), lost(1).to_vec());
    forget_seen();
    window.present();
    assert_eq!(losses(), lost(2).to_vec());
    forget_seen();

    window.present();

    assert_eq!(seen(), changed(3).to_vec());
    forget_seen();
    window.present();
    window.present();
    assert_eq!(seen(), Vec::<String>::new());
    assert!(!OverlayShared::global().is_bound());
    assert_eq!(prepare_d3d12().err(), Some(AmmlStatus::NOT_AVAILABLE));
    let log = LogFile::wait_for(&harness.logs().join("loader.log"), DROP_LINE);
    assert_eq!(log.matches(DROP_LINE).count(), 1, "{log}");
}

#[test]
fn dropped_frame_the_last_one_lets_go_of_the_device_and_the_queue() {
    let window = D3d12Window::new();
    // DXGI keeps a reference for each buffer it has presented, so both are presented before the overlay is there.
    window.present();
    window.present();
    window.wait();
    let before = (references(window.device()), references(&window.queue));
    let harness = start();
    let (adapter, key) = texture(&harness);
    drawing(&harness, RED_MOD, AmmlBand::NORMAL, on_red);
    drawing(&harness, OTHER_MOD, AmmlBand::LAST, on_panicking);
    window.submit();
    window.present();
    PANICS.store(3, Ordering::SeqCst);
    for _ in 0..3 {
        window.present();
    }
    assert!(adapter.book().drawable(key).is_ok(), "the first drops keep the texture");

    window.present();
    // The game's own submits after that are not kept.
    window.submit();
    window.present();
    window.wait();

    assert_eq!(OverlayShared::global().queue().get(), None);
    assert_eq!((references(window.device()), references(&window.queue)), before);
    assert!(adapter.book().drawable(key).is_ok(), "the game keeps its device, so the texture stays");
}

#[test]
fn dropped_frame_a_start_that_fails_after_a_drop_announces_the_loss() {
    let harness = start();
    drawing(&harness, RED_MOD, AmmlBand::NORMAL, on_red);
    drawing(&harness, OTHER_MOD, AmmlBand::LAST, on_panicking);
    let window = bound();
    PANICS.store(1, Ordering::SeqCst);
    window.present();
    forget_seen();
    // The device cannot make the objects of the next surface.
    window.remove_device();

    window.present();

    let not_ready = AmmlStatus::NOT_READY.0;
    let mut expected = lost(1).to_vec();
    expected.extend(changed(1));
    expected.extend([format!("red status={not_ready}"), format!("blue status={not_ready}")]);
    assert_eq!(seen(), expected);
}

#[test]
fn dropped_frame_a_device_removed_while_there_is_no_surface_announces_the_loss() {
    let harness = start();
    drawing(&harness, OTHER_MOD, AmmlBand::LAST, on_panicking);
    let listener = ModListener { owner: RED_MOD, callback: on_red, user: RED_MOD };
    let events = harness.state.events();
    let red = events.listen(FramePresent::ID, FramePresent::D3D12_VERSION, AmmlBand::NORMAL, listener).unwrap();
    let window = bound();
    PANICS.store(1, Ordering::SeqCst);
    window.present();
    // With no listener left, the present after the drop makes no new surface.
    assert!(events.unlisten(red));
    assert_eq!(events.remove_owner(OTHER_MOD), 2);
    events.reopen_owner(OTHER_MOD);
    listen(&harness, SurfaceLost::ID, 1, OTHER_MOD, AmmlBand::NORMAL, on_lost);
    forget_seen();
    window.present();
    assert_eq!(losses(), lost(1).to_vec());
    forget_seen();
    window.remove_device();

    window.present();
    window.present();

    assert_eq!(seen(), changed(1).to_vec());
}

#[test]
fn dropped_frame_none_with_a_full_ring_and_a_stream_counts_the_skip() {
    let harness = start();
    drawing(&harness, RED_MOD, AmmlBand::NORMAL, on_red);
    let window = bound();
    let gate = window.block_queue();
    let present = || {
        // SAFETY: the chain is live; the flag keeps a present with a blocked queue from waiting.
        let _ = unsafe { window.chain.Present(0, DXGI_PRESENT_DO_NOT_WAIT) };
    };
    for _ in 0..FrameRing::SLOTS {
        present();
    }
    let capture = harness.state.capture();
    let streams = [AmmlShotLayers::GAME_ONLY, AmmlShotLayers::WITH_OVERLAYS].map(|layers| {
        let request = AmmlCaptureRequest {
            size: AmmlCaptureRequest::SIZE_V1,
            layers,
            ring: 2,
            _reserved: 0,
            every_nth_present: 1,
            max_width: 0,
            max_height: 0,
        };
        capture.open_capture(RED_MOD, &request).unwrap()
    });
    forget_seen();

    present();
    present();

    for stream in streams {
        assert_eq!(capture.skipped(stream), Some(2));
        assert_eq!(capture.free_slots(stream), 2);
    }
    // SAFETY: the fence is live.
    unsafe { gate.Signal(1) }.unwrap();
}

#[test]
fn dropped_frame_none_with_a_full_ring_and_a_screenshot_waits() {
    let harness = start();
    drawing(&harness, RED_MOD, AmmlBand::NORMAL, on_red);
    let window = bound();
    let gate = window.block_queue();
    let present = || {
        // The queue is blocked, so a present that waits would not return.
        // SAFETY: the chain is live.
        let _ = unsafe { window.chain.Present(0, DXGI_PRESENT_DO_NOT_WAIT) };
    };
    for _ in 0..FrameRing::SLOTS {
        present();
    }
    forget_seen();
    let id = shot(&harness, "full.png", AmmlShotLayers::WITH_OVERLAYS);

    present();
    harness.state.owner_events().drain(harness.state.events());

    // No list, so no surface and no drop; the screenshot is neither taken nor failed.
    assert_eq!(seen(), vec![format!("red status={}", AmmlStatus::NOT_READY.0)]);
    // SAFETY: the fence is live.
    unsafe { gate.Signal(1) }.unwrap();
    present_until(&harness, &window, &format!("written {id} ok=1"));
}
