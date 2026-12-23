use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;

use amml::{D3d12Frame, FrameRing, GpuProgress};
use amml_abi::{AmmlD3d12Surface, AmmlStatus};
use windows::Win32::Graphics::Direct3D12::{D3D12_HEAP_TYPE_DEFAULT, D3D12_HEAP_TYPE_UPLOAD};
use windows::Win32::Graphics::Dxgi::IDXGISwapChain;
use windows::core::Interface;

use crate::support::{D3d12Window, SwapWindow};

const RED: [f32; 4] = [1.0, 0.0, 0.0, 1.0];
const GREEN: [f32; 4] = [0.0, 1.0, 0.0, 1.0];

fn ring(window: &D3d12Window) -> (FrameRing, Arc<GpuProgress>, IDXGISwapChain) {
    let progress = Arc::new(GpuProgress::new());
    let ring = FrameRing::new(window.device(), &window.queue, progress.clone()).unwrap();
    (ring, progress, window.chain.cast().unwrap())
}

fn clear(frame: &D3d12Frame, colour: &[f32; 4]) {
    // SAFETY: the list is open and the target is the view of the frame's back buffer.
    unsafe { frame.list().ClearRenderTargetView(frame.target(), colour, None) };
}

#[test]
fn a_submitted_frame_draws_and_leaves_no_buffer_held() {
    let window = D3d12Window::with_debug_layer();
    let (mut ring, _progress, chain) = ring(&window);
    let buffer = window.back_buffer();
    let held = D3d12Window::references(&buffer);

    let frame = ring.open(&chain).unwrap();
    assert!(D3d12Window::references(&buffer) > held);
    clear(&frame, &RED);
    ring.submit(frame).unwrap();

    assert_eq!(D3d12Window::references(&buffer), held);
    assert_eq!(window.pixel(&buffer), [255, 0, 0, 255]);
    assert_eq!(window.debug_errors(), Vec::<String>::new());
}

#[test]
fn a_discarded_frame_leaves_the_picture() {
    let window = D3d12Window::with_debug_layer();
    let (mut ring, progress, chain) = ring(&window);
    let buffer = window.back_buffer();
    let held = D3d12Window::references(&buffer);
    let frame = ring.open(&chain).unwrap();
    clear(&frame, &RED);
    ring.submit(frame).unwrap();

    let frame = ring.open(&chain).unwrap();
    clear(&frame, &GREEN);
    ring.discard(frame);

    assert_eq!(D3d12Window::references(&buffer), held);
    assert_eq!(window.pixel(&buffer), [255, 0, 0, 255]);
    assert_eq!(progress.last_submitted(), 1);
    assert_eq!(window.debug_errors(), Vec::<String>::new());
}

#[test]
fn a_panic_drops_the_frame_and_the_next_one_draws() {
    let window = D3d12Window::with_debug_layer();
    let (mut ring, progress, chain) = ring(&window);
    let buffer = window.back_buffer();

    let caught = catch_unwind(AssertUnwindSafe(|| {
        let _frame = ring.open(&chain).unwrap();
        panic!("a listener failed");
    }));

    assert!(caught.is_err());
    assert!(!progress.open_on_this_thread());
    let frame = ring.open(&chain).unwrap();
    clear(&frame, &GREEN);
    ring.submit(frame).unwrap();
    assert_eq!(window.pixel(&buffer), [0, 255, 0, 255]);
    assert_eq!(window.debug_errors(), Vec::<String>::new());
}

#[test]
fn the_surface_describes_the_open_frame() {
    let window = D3d12Window::with_debug_layer();
    let (mut ring, _progress, chain) = ring(&window);
    let frame = ring.open(&chain).unwrap();

    let surface = frame.surface(7);

    assert_eq!(surface.size, AmmlD3d12Surface::SIZE_V1);
    assert_eq!((surface.width, surface.height), (SwapWindow::SIZE, SwapWindow::SIZE));
    assert_eq!(surface.device_epoch, 7);
    assert_eq!(surface.device, window.device().as_raw());
    assert_eq!(surface.list, frame.list().as_raw());
    assert_eq!(surface.target, frame.target().ptr);
    assert_eq!((surface.frame, surface.completed), (1, 0));
    assert_eq!(frame.number(), 1);
    ring.submit(frame).unwrap();
    window.wait();
    assert_eq!(window.debug_errors(), Vec::<String>::new());
}

#[test]
fn a_copy_takes_the_picture_as_drawn_so_far() {
    let window = D3d12Window::with_debug_layer();
    let (mut ring, _progress, chain) = ring(&window);
    let buffer = window.back_buffer();
    let dest = window.texture(SwapWindow::SIZE, D3D12_HEAP_TYPE_DEFAULT);

    let frame = ring.open(&chain).unwrap();
    clear(&frame, &RED);
    assert_eq!(frame.copy_to(&dest), Ok(()));
    clear(&frame, &GREEN);
    ring.submit(frame).unwrap();

    assert_eq!(window.pixel_of_copy(&dest), [255, 0, 0, 255]);
    assert_eq!(window.pixel(&buffer), [0, 255, 0, 255]);
    assert_eq!(window.debug_errors(), Vec::<String>::new());
}

#[test]
fn a_copy_into_a_wrong_destination_is_refused() {
    let window = D3d12Window::with_debug_layer();
    let (mut ring, _progress, chain) = ring(&window);
    let buffer = window.back_buffer();
    let small = window.texture(SwapWindow::SIZE / 2, D3D12_HEAP_TYPE_DEFAULT);
    let not_a_texture = window.buffer(256, D3D12_HEAP_TYPE_UPLOAD);

    let frame = ring.open(&chain).unwrap();

    assert_eq!(frame.copy_to(&small), Err(AmmlStatus::REFUSED));
    assert_eq!(frame.copy_to(&buffer), Err(AmmlStatus::REFUSED));
    assert_eq!(frame.copy_to(&not_a_texture), Err(AmmlStatus::INVALID_ARGUMENT));
    ring.submit(frame).unwrap();
    window.wait();
    assert_eq!(window.debug_errors(), Vec::<String>::new());
}

// Without the debug layer, which reports the second close this test makes on purpose.
#[test]
fn a_list_that_cannot_close_is_dropped_and_the_slot_draws_again() {
    let window = D3d12Window::new();
    let (mut ring, progress, chain) = ring(&window);
    let buffer = window.back_buffer();
    let frame = ring.open(&chain).unwrap();
    // SAFETY: the list is open. A listener must not close it, so the close in `submit` fails.
    unsafe { frame.list().Close() }.unwrap();

    assert!(ring.submit(frame).is_err());

    assert_eq!(progress.last_submitted(), 0);
    assert!(!progress.open_on_this_thread());
    let frame = ring.open(&chain).unwrap();
    clear(&frame, &GREEN);
    assert_eq!(ring.submit(frame).unwrap(), 1);
    assert_eq!(ring.allocators(), 1);
    assert_eq!(window.pixel(&buffer), [0, 255, 0, 255]);
}
