use std::sync::Arc;
use std::time::{Duration, Instant};

use amml::{FrameRing, GpuProgress, GpuWait, OpenError};
use windows::Win32::Graphics::Dxgi::IDXGISwapChain;
use windows::core::{IUnknown, Interface};

use crate::support::D3d12Window;

fn ring(window: &D3d12Window) -> (FrameRing, Arc<GpuProgress>, IDXGISwapChain) {
    let progress = Arc::new(GpuProgress::new());
    let ring = FrameRing::new(window.device(), &window.queue, progress.clone()).unwrap();
    (ring, progress, window.chain.cast().unwrap())
}

fn submit_one(ring: &mut FrameRing, chain: &IDXGISwapChain) -> u64 {
    let frame = ring.open(chain).unwrap();
    ring.submit(frame).unwrap()
}

#[test]
fn slots_are_used_again() {
    let window = D3d12Window::with_debug_layer();
    let (mut ring, progress, chain) = ring(&window);

    for number in 1..=40 {
        assert_eq!(submit_one(&mut ring, &chain), number);
        window.wait();
        window.present();
    }

    assert_eq!(ring.allocators(), 1);
    assert_eq!(progress.last_submitted(), 40);
    assert_eq!(progress.completed(), 40);
    window.wait();
    assert_eq!(window.debug_errors(), Vec::<String>::new());
}

#[test]
fn a_full_ring_gives_no_frame() {
    let window = D3d12Window::with_debug_layer();
    let (mut ring, progress, chain) = ring(&window);
    let gate = window.block_queue();
    for _ in 0..FrameRing::SLOTS {
        submit_one(&mut ring, &chain);
    }

    let start = Instant::now();
    let ninth = ring.open(&chain);

    assert!(matches!(ninth, Err(OpenError::Full)));
    assert!(start.elapsed() < Duration::from_millis(50));
    assert_eq!(ring.allocators(), FrameRing::SLOTS);
    assert!(!progress.open_on_this_thread());
    // SAFETY: the fence is live.
    unsafe { gate.Signal(1) }.unwrap();
    window.wait();
    assert_eq!(submit_one(&mut ring, &chain), 9);
    window.wait();
    assert_eq!(window.debug_errors(), Vec::<String>::new());
}

#[test]
fn a_second_frame_is_refused_while_one_is_open() {
    let window = D3d12Window::with_debug_layer();
    let (mut ring, _progress, chain) = ring(&window);
    let first = ring.open(&chain).unwrap();

    assert!(matches!(ring.open(&chain), Err(OpenError::Failed(_))));

    ring.submit(first).unwrap();
    submit_one(&mut ring, &chain);
    window.wait();
    assert_eq!(window.debug_errors(), Vec::<String>::new());
}

#[test]
fn a_ring_dropped_while_busy_releases_nothing_in_use() {
    let window = D3d12Window::with_debug_layer();
    let (mut ring, _progress, chain) = ring(&window);
    let gate = window.block_queue();
    submit_one(&mut ring, &chain);

    drop(ring);

    assert_eq!(window.debug_errors(), Vec::<String>::new());
    // SAFETY: the fence is live.
    unsafe { gate.Signal(1) }.unwrap();
    window.wait();
    assert_eq!(window.debug_errors(), Vec::<String>::new());
}

#[test]
fn a_new_ring_goes_on_with_the_frame_numbers() {
    let window = D3d12Window::with_debug_layer();
    let (mut first, progress, chain) = ring(&window);
    submit_one(&mut first, &chain);
    assert_eq!(progress.wait_idle(Duration::from_secs(2)), GpuWait::Done);
    drop(first);

    let mut second = FrameRing::new(window.device(), &window.queue, progress.clone()).unwrap();

    assert_eq!(progress.completed(), 1);
    assert_eq!(submit_one(&mut second, &chain), 2);
    window.wait();
    assert_eq!(window.debug_errors(), Vec::<String>::new());
}

#[test]
fn a_removed_device_counts_as_finished() {
    let window = D3d12Window::with_debug_layer();
    let (mut ring, progress, chain) = ring(&window);
    let _gate = window.block_queue();
    for _ in 0..FrameRing::SLOTS {
        submit_one(&mut ring, &chain);
    }

    window.remove_device();

    assert!(progress.completed() >= progress.last_submitted());
    assert_eq!(progress.wait_idle(Duration::from_millis(100)), GpuWait::Done);
    assert!(matches!(ring.open(&chain), Err(OpenError::Failed(_))));
    drop(ring);
    assert_eq!(window.debug_errors(), Vec::<String>::new());
}

#[test]
fn a_ring_dropped_on_a_removed_device_lets_a_new_device_be_made() {
    let window = D3d12Window::new();
    let (mut ring, progress, chain) = ring(&window);
    let gate = window.block_queue();
    submit_one(&mut ring, &chain);

    window.remove_device();
    drop(ring);
    drop((progress, chain, gate));

    // Fails while anything holds the removed device.
    let window = window.rebuild();
    let (mut ring, _progress, chain) = self::ring(&window);
    assert_eq!(submit_one(&mut ring, &chain), 1);
    window.wait();
}

#[test]
fn a_ring_dropped_with_an_open_frame_keeps_its_allocator() {
    let window = D3d12Window::with_debug_layer();
    // Each object of the device holds a reference to it, so a kept slot shows in the count.
    let before = device_references(&window);
    let (mut ring, progress, chain) = ring(&window);
    // The slot has a finished frame, so only the open one holds it.
    submit_one(&mut ring, &chain);
    window.wait();
    let frame = ring.open(&chain).unwrap();

    drop(ring);
    drop(frame);

    assert!(!progress.open_on_this_thread());
    drop((progress, chain));
    assert!(device_references(&window) > before, "the allocator of the open frame was released");
    window.wait();
    assert_eq!(window.debug_errors(), Vec::<String>::new());
}

fn device_references(window: &D3d12Window) -> u32 {
    let unknown: IUnknown = window.device().cast().unwrap();
    // SAFETY: the object is live, and the reference added is released at once.
    unsafe {
        (unknown.vtable().AddRef)(unknown.as_raw());
        (unknown.vtable().Release)(unknown.as_raw())
    }
}
