use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use amml::{
    CaptureImage, CaptureJob, CaptureRead, D3d12Capture, D3d12Frame, FrameRing, GpuProgress, OverlayService, PixelRows,
    ReadbackImage,
};
use amml_abi::{AmmlCaptureRequest, AmmlShotLayers, AmmlStatus};
use amml_runtime::{CapturePoint, ShotRequest};
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Dxgi::IDXGISwapChain;
use windows::core::Interface;

use crate::support::{D3d12Window, Harness, SwapWindow};

const RED: [f32; 4] = [1.0, 0.0, 0.0, 1.0];
const GREEN: [f32; 4] = [0.0, 1.0, 0.0, 1.0];
// A row of this width is not a whole number of copy pitches.
const WIDTH: u32 = 65;

struct Rig {
    window: D3d12Window,
    ring: FrameRing,
    progress: Arc<GpuProgress>,
    chain: IDXGISwapChain,
    capture: D3d12Capture,
}

impl Rig {
    fn new() -> Self {
        let window = D3d12Window::with_debug_layer();
        window.resize(WIDTH, SwapWindow::SIZE).unwrap();
        let progress = Arc::new(GpuProgress::new());
        let ring = FrameRing::new(window.device(), &window.queue, progress.clone()).unwrap();
        let chain = window.chain.cast().unwrap();
        Self { window, ring, progress, chain, capture: D3d12Capture::new() }
    }

    fn open(&mut self, colour: &[f32; 4]) -> D3d12Frame {
        let frame = self.ring.open(&self.chain).unwrap();
        clear(&frame, colour, None);
        frame
    }

    fn request(&mut self, frame: &D3d12Frame, jobs: Vec<CaptureJob>) -> Result<(), Vec<CaptureJob>> {
        self.capture.request(self.window.device(), frame, jobs)
    }

    // One frame cleared to `colour` with a copy for `jobs`, run by the GPU.
    fn copy(&mut self, colour: &[f32; 4], jobs: Vec<CaptureJob>) {
        let frame = self.open(colour);
        self.request(&frame, jobs).unwrap();
        self.ring.submit(frame).unwrap();
        self.window.wait();
    }

    fn poll(&mut self) -> Vec<CaptureRead> {
        self.capture.poll(self.progress.completed())
    }

    // The one image of the reads that are ready now.
    fn image(&mut self) -> Arc<ReadbackImage> {
        let mut reads = self.poll();
        assert_eq!(reads.len(), 1);
        mapped(reads.remove(0))
    }

    fn assert_no_errors(&self) {
        assert_eq!(self.window.debug_errors(), Vec::<String>::new());
    }
}

fn clear(frame: &D3d12Frame, colour: &[f32; 4], rect: Option<RECT>) {
    let rects = rect.map(|rect| [rect]);
    // SAFETY: the list is open and the target is the view of the frame's back buffer.
    unsafe { frame.list().ClearRenderTargetView(frame.target(), colour, rects.as_ref().map(|rects| &rects[..])) };
}

fn mapped(read: CaptureRead) -> Arc<ReadbackImage> {
    match read.image {
        Some(CaptureImage::Mapped(image)) => image,
        other => panic!("not a mapped image: {other:?}"),
    }
}

fn pixel(image: &ReadbackImage, x: u32, y: u32) -> [u8; 4] {
    let at = y as usize * image.pitch() + x as usize * 4;
    image.bytes()[at..at + 4].try_into().unwrap()
}

fn shot(id: u64, path: PathBuf) -> CaptureJob {
    CaptureJob::Shot(ShotRequest { id, owner: 0, path })
}

fn jobs(id: u64) -> Vec<CaptureJob> {
    vec![shot(id, PathBuf::from("unused.png"))]
}

fn png_pixel(path: &Path, x: usize, y: usize) -> [u8; 3] {
    let decoder = png::Decoder::new(std::io::BufReader::new(File::open(path).unwrap()));
    let mut reader = decoder.read_info().unwrap();
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut pixels).unwrap();
    let at = y * info.line_size + x * 3;
    [pixels[at], pixels[at + 1], pixels[at + 2]]
}

// A loader with the overlay bound to a D3D11 chain, so that screenshots and streams are accepted.
fn bound() -> (Harness, SwapWindow) {
    let harness = Harness::start();
    assert!(OverlayService::install(harness.state));
    harness.state.events().gate().open();
    let window = SwapWindow::new();
    window.present();
    (harness, window)
}

fn stream_request() -> AmmlCaptureRequest {
    AmmlCaptureRequest {
        size: AmmlCaptureRequest::SIZE_V1,
        layers: AmmlShotLayers::WITH_OVERLAYS,
        ring: 2,
        _reserved: 0,
        every_nth_present: 1,
        max_width: 0,
        max_height: 0,
    }
}

#[test]
fn a_mapped_copy_has_the_pixels_of_the_back_buffer() {
    let mut rig = Rig::new();
    let frame = rig.open(&RED);
    // The last pixel of the second row.
    clear(&frame, &GREEN, Some(RECT { left: 64, top: 1, right: 65, bottom: 2 }));
    rig.request(&frame, jobs(1)).unwrap();
    rig.ring.submit(frame).unwrap();
    assert!(rig.capture.poll(0).is_empty());
    rig.window.wait();

    let image = rig.image();

    assert_eq!((image.width(), image.height()), (WIDTH, SwapWindow::SIZE));
    assert!(image.pitch() > WIDTH as usize * 4);
    assert_eq!(pixel(&image, 0, 0), [255, 0, 0, 255]);
    assert_eq!(pixel(&image, 64, 1), [0, 255, 0, 255]);
    assert_eq!(pixel(&image, 0, 2), [255, 0, 0, 255]);
    assert_eq!(pixel(&image, 64, SwapWindow::SIZE - 1), [255, 0, 0, 255]);
    rig.assert_no_errors();
}

#[test]
fn the_render_thread_reads_no_pixels() {
    let mut rig = Rig::new();
    let harness = Harness::start();
    let path = harness.root.path().join("shot.png");
    rig.copy(&GREEN, vec![shot(1, path.clone())]);

    let reads = rig.poll();
    let Some(CaptureImage::Mapped(image)) = reads[0].image.clone() else { panic!("{reads:?}") };
    for read in reads {
        harness.state.capture().deliver(read);
    }
    assert_eq!(harness.state.capture().wait_written(Duration::from_secs(10)), 0);

    assert_eq!(image.reads_on_render_thread(), 0);
    assert_eq!(image.reads_elsewhere(), 1);
    assert_eq!(png_pixel(&path, 64, 1), [0, 255, 0]);
    rig.assert_no_errors();
}

#[test]
fn a_buffer_goes_back_after_the_worker_dropped_it() {
    let mut rig = Rig::new();
    let mut images = Vec::new();
    for id in 0..D3d12Capture::SLOTS as u64 {
        rig.copy(&RED, jobs(id));
        images.push(rig.image());
    }
    assert!(!rig.capture.has_free());

    let released = images.pop().unwrap();
    let address = released.bytes().as_ptr();
    drop(released);

    assert!(rig.capture.has_free());
    rig.copy(&GREEN, jobs(9));
    let again = rig.image();
    assert_eq!(again.bytes().as_ptr(), address);
    assert_eq!(pixel(&again, 0, 0), [0, 255, 0, 255]);
    rig.assert_no_errors();
}

#[test]
fn a_buffer_of_another_size_is_made_again() {
    let mut rig = Rig::new();
    rig.copy(&RED, jobs(1));
    drop(rig.image());
    rig.window.resize(32, 16).unwrap();

    rig.copy(&GREEN, jobs(2));
    let image = rig.image();

    assert_eq!((image.width(), image.height()), (32, 16));
    assert_eq!(pixel(&image, 31, 15), [0, 255, 0, 255]);
    rig.assert_no_errors();
}

#[test]
fn no_free_buffer_makes_no_copy() {
    let mut rig = Rig::new();
    let (harness, _bound) = bound();
    let service = harness.state.capture();
    let stream = service.open_capture(0, &stream_request()).unwrap();
    let path = harness.root.path().join("later.png");
    let id = service.screenshot(0, &path, AmmlShotLayers::WITH_OVERLAYS).unwrap();
    let frame = rig.open(&RED);
    for held in 0..D3d12Capture::SLOTS as u64 {
        assert!(rig.capture.has_free());
        rig.request(&frame, jobs(100 + held)).unwrap();
    }
    assert!(!rig.capture.has_free());

    service.skip(CapturePoint::AfterNormalBand, 1);
    let refused = rig.request(&frame, jobs(200));

    assert_eq!(refused, Err(jobs(200)));
    assert_eq!(service.skipped(stream), Some(1));
    assert_eq!(service.free_slots(stream), 2);
    // The screenshot still waits, and the next frame with room takes it.
    let due = service.due(CapturePoint::AfterNormalBand, 2);
    assert_eq!(due, vec![shot(id, path), CaptureJob::Stream { stream, present: 2 }]);
    rig.ring.submit(frame).unwrap();
    rig.window.wait();
    assert_eq!(rig.poll().len(), D3d12Capture::SLOTS);
    rig.assert_no_errors();
}

#[test]
fn a_copy_not_ready_after_30_presents_fails() {
    let mut rig = Rig::new();
    let gate = rig.window.block_queue();
    let frame = rig.open(&RED);
    rig.request(&frame, jobs(1)).unwrap();
    rig.ring.submit(frame).unwrap();

    for _ in 1..D3d12Capture::MAX_WAIT_FRAMES {
        assert!(rig.poll().is_empty());
    }
    let reads = rig.poll();

    assert_eq!(reads.len(), 1);
    assert_eq!(reads[0].jobs, jobs(1));
    assert!(reads[0].image.is_none());
    // The GPU still has the copy, so its buffer is not taken again.
    let frame = rig.open(&GREEN);
    for id in 1..D3d12Capture::SLOTS as u64 {
        rig.request(&frame, jobs(id)).unwrap();
    }
    assert!(!rig.capture.has_free());
    rig.ring.submit(frame).unwrap();
    // SAFETY: the fence is live.
    unsafe { gate.Signal(1) }.unwrap();
    rig.window.wait();
    assert_eq!(rig.poll().len(), D3d12Capture::SLOTS - 1);
    assert!(rig.capture.has_free());
    rig.assert_no_errors();
}

#[test]
fn a_release_while_the_worker_reads_keeps_the_buffer() {
    let mut rig = Rig::new();
    rig.copy(&RED, jobs(1));
    let held = rig.image();

    assert!(rig.capture.release().is_empty());
    rig.copy(&GREEN, jobs(2));

    assert_eq!(pixel(&held, 64, 1), [255, 0, 0, 255]);
    assert_eq!(pixel(&rig.image(), 64, 1), [0, 255, 0, 255]);
    rig.assert_no_errors();
}

#[test]
fn a_release_with_a_copy_in_flight_fails_it_and_keeps_the_buffer() {
    let mut rig = Rig::new();
    let gate = rig.window.block_queue();
    let frame = rig.open(&RED);
    rig.request(&frame, jobs(1)).unwrap();
    rig.ring.submit(frame).unwrap();

    assert_eq!(rig.capture.release(), jobs(1));

    assert!(rig.poll().is_empty());
    // SAFETY: the fence is live.
    unsafe { gate.Signal(1) }.unwrap();
    rig.window.wait();
    assert!(rig.poll().is_empty());
    rig.assert_no_errors();
}

#[test]
fn a_stream_closed_while_the_worker_reads_frees_the_buffer() {
    let mut rig = Rig::new();
    let (harness, _bound) = bound();
    let service = harness.state.capture();
    let stream = service.open_capture(0, &stream_request()).unwrap();
    let due = service.due(CapturePoint::AfterNormalBand, 1);
    assert_eq!(due, vec![CaptureJob::Stream { stream, present: 1 }]);
    rig.copy(&RED, due);

    for read in rig.poll() {
        service.deliver(read);
    }
    assert_eq!(service.close(stream), Ok(()));
    assert_eq!(service.wait_written(Duration::from_secs(10)), 0);

    assert!(!service.has_work());
    let frame = rig.open(&GREEN);
    for id in 0..D3d12Capture::SLOTS as u64 {
        rig.request(&frame, jobs(id)).unwrap();
    }
    rig.ring.submit(frame).unwrap();
    rig.window.wait();
    rig.assert_no_errors();
}

#[test]
fn the_copy_of_a_closed_stream_is_not_read() {
    let mut rig = Rig::new();
    let (harness, _bound) = bound();
    let service = harness.state.capture();
    let stream = service.open_capture(0, &stream_request()).unwrap();
    let due = service.due(CapturePoint::AfterNormalBand, 1);
    rig.copy(&RED, due);
    let reads = rig.poll();
    let Some(CaptureImage::Mapped(image)) = reads[0].image.clone() else { panic!("{reads:?}") };

    assert_eq!(service.close(stream), Ok(()));
    for read in reads {
        service.deliver(read);
    }
    assert_eq!(service.wait_written(Duration::from_secs(10)), 0);

    assert_eq!(image.reads_elsewhere(), 0);
    assert_eq!(service.give_back(stream, 1), Err(AmmlStatus::STALE));
    rig.assert_no_errors();
}

// Three streams of three slots, each slot with the copy of a present of its own, wait for the worker.
#[test]
fn copies_that_wait_for_the_worker_leave_a_free_buffer() {
    let mut rig = Rig::new();
    let mut held = Vec::new();
    for id in 0..9 {
        assert!(rig.capture.has_free(), "copy {id} found no buffer");
        rig.copy(&RED, jobs(id));
        held.push(rig.image());
    }

    assert!(rig.capture.has_free());
    rig.assert_no_errors();
}
