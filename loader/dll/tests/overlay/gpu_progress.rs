use std::ffi::c_void;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use amml::{FrameRing, GpuProgress, GpuWait};
use windows::Win32::Graphics::Direct3D12::ID3D12Resource;
use windows::Win32::Graphics::Dxgi::IDXGISwapChain;
use windows::core::Interface;

use crate::support::D3d12Window;

fn ring(window: &D3d12Window) -> (FrameRing, Arc<GpuProgress>, IDXGISwapChain) {
    let progress = Arc::new(GpuProgress::new());
    let ring = FrameRing::new(window.device(), &window.queue, progress.clone()).unwrap();
    (ring, progress, window.chain.cast().unwrap())
}

#[test]
fn wait_idle_gives_up_at_its_limit() {
    let window = D3d12Window::with_debug_layer();
    let (mut ring, progress, chain) = ring(&window);
    let gate = window.block_queue();
    let frame = ring.open(&chain).unwrap();
    ring.submit(frame).unwrap();

    let start = Instant::now();
    let waited = progress.wait_idle(Duration::from_millis(100));

    assert_eq!(waited, GpuWait::TimedOut);
    assert!(start.elapsed() >= Duration::from_millis(100));
    assert!(start.elapsed() < Duration::from_secs(1));
    // SAFETY: the fence is live.
    unsafe { gate.Signal(1) }.unwrap();
    assert_eq!(progress.wait_idle(Duration::from_secs(2)), GpuWait::Done);
    assert_eq!(progress.completed(), 1);
    assert_eq!(window.debug_errors(), Vec::<String>::new());
}

#[test]
fn wait_idle_waits_for_a_frame_open_on_another_thread() {
    let window = D3d12Window::with_debug_layer();
    let (mut ring, progress, chain) = ring(&window);
    let frame = ring.open(&chain).unwrap();
    let (sender, receiver) = mpsc::channel();
    let waiter = progress.clone();
    let thread = thread::spawn(move || {
        assert!(!waiter.open_on_this_thread());
        let waited = waiter.wait_idle(Duration::from_secs(5));
        sender.send((waited, waiter.completed())).unwrap();
    });

    assert!(receiver.recv_timeout(Duration::from_millis(100)).is_err());
    ring.submit(frame).unwrap();

    assert_eq!(receiver.recv_timeout(Duration::from_secs(5)).unwrap(), (GpuWait::Done, 1));
    thread.join().unwrap();
    assert_eq!(window.debug_errors(), Vec::<String>::new());
}

#[test]
fn wait_idle_does_not_wait_for_a_frame_of_its_own_thread() {
    let window = D3d12Window::with_debug_layer();
    let (mut ring, progress, chain) = ring(&window);
    let frame = ring.open(&chain).unwrap();
    assert!(progress.open_on_this_thread());

    let start = Instant::now();
    assert_eq!(progress.wait_idle(Duration::from_secs(5)), GpuWait::Done);

    assert!(start.elapsed() < Duration::from_secs(1));
    ring.discard(frame);
    assert!(!progress.open_on_this_thread());
    assert_eq!(progress.last_submitted(), 0);
    assert_eq!(window.debug_errors(), Vec::<String>::new());
}

// Runs `end`, which ends the open frame, while another thread waits in `wait_idle`; gives the references on `buffer`
// that the other thread sees when its wait is over.
fn references_at_wake(progress: &Arc<GpuProgress>, buffer: &ID3D12Resource, end: impl FnOnce()) -> u32 {
    let waiter = progress.clone();
    let address = buffer.as_raw() as usize;
    let thread = thread::spawn(move || {
        assert_eq!(waiter.wait_idle(Duration::from_secs(5)), GpuWait::Done);
        let raw = address as *mut c_void;
        // SAFETY: the caller keeps its reference to the buffer until this thread is joined.
        D3d12Window::references(unsafe { ID3D12Resource::from_raw_borrowed(&raw) }.unwrap())
    });
    // The waiter must be waiting before the frame ends.
    thread::sleep(Duration::from_millis(100));
    end();
    thread.join().unwrap()
}

#[test]
fn a_waiter_wakes_after_the_back_buffer_is_released() {
    let window = D3d12Window::with_debug_layer();
    let (mut ring, progress, chain) = ring(&window);
    let buffer = window.back_buffer();
    let held = D3d12Window::references(&buffer);

    let frame = ring.open(&chain).unwrap();
    let submitted = references_at_wake(&progress, &buffer, || {
        ring.submit(frame).unwrap();
    });
    let frame = ring.open(&chain).unwrap();
    let discarded = references_at_wake(&progress, &buffer, || ring.discard(frame));
    let frame = ring.open(&chain).unwrap();
    let unwound = references_at_wake(&progress, &buffer, || {
        let caught = catch_unwind(AssertUnwindSafe(move || {
            let _frame = frame;
            panic!("a listener failed");
        }));
        assert!(caught.is_err());
    });

    assert_eq!((submitted, discarded, unwound), (held, held, held));
    window.wait();
    assert_eq!(window.debug_errors(), Vec::<String>::new());
}

// Without the debug layer, which reports the second close this test makes on purpose.
#[test]
fn a_waiter_wakes_after_the_back_buffer_of_a_failed_close_is_released() {
    let window = D3d12Window::new();
    let (mut ring, progress, chain) = ring(&window);
    let buffer = window.back_buffer();
    let held = D3d12Window::references(&buffer);
    let frame = ring.open(&chain).unwrap();
    // SAFETY: the list is open. A listener must not close it, so the close in `submit` fails.
    unsafe { frame.list().Close() }.unwrap();

    let failed = references_at_wake(&progress, &buffer, || assert!(ring.submit(frame).is_err()));

    assert_eq!(failed, held);
}
