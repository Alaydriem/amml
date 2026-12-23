use std::time::{Duration, Instant};

use amml::{CostLine, CostWindow, OverlayPath, PresentCost, PresentSample};

fn micros(us: u64) -> Duration {
    Duration::from_micros(us)
}

// A present at `now` that took 100 us before the original, made no surface and spent no time in it.
fn present_at(now: Instant) -> PresentSample {
    PresentSample { now, before: micros(100), surface: micros(0), inside: micros(0), unasked: 0, asked: 0 }
}

// Notes `MIN_FRAMES` presents 20 ms apart from `start`; the last one closes the window. Gives its line and time.
fn full_window(window: &mut CostWindow, start: Instant) -> (CostLine, Instant) {
    let step = Duration::from_millis(20);
    let mut closed = None;
    let mut now = start;
    for frame in 0..CostWindow::MIN_FRAMES {
        now = start + step * u32::try_from(frame).unwrap();
        closed = window.note(present_at(now));
    }
    (closed.unwrap(), now)
}

#[test]
fn a_window_closes_at_600_frames_and_10_seconds_with_means_and_maxima() {
    let start = Instant::now();
    let mut window = CostWindow::new();
    let step = Duration::from_millis(20);
    let mut closed = Vec::new();
    for frame in 0..CostWindow::MIN_FRAMES {
        let now = start + step * u32::try_from(frame).unwrap();
        // Every 100th frame makes a surface nobody asked for and is slow; the others cost 100 us with no surface.
        let slow = frame % 100 == 0;
        let (before, surface, unasked) =
            if slow { (micros(1_000), micros(400), 1) } else { (micros(100), micros(0), 0) };
        closed.extend(window.note(PresentSample { now, before, surface, inside: micros(0), unasked, asked: 0 }));
    }

    let frames = CostWindow::MIN_FRAMES;
    assert_eq!(
        closed,
        vec![CostLine {
            frames,
            before_us_mean: (6 * 1_000 + 594 * 100) / frames,
            before_us_max: 1_000,
            surface_us_mean: 6 * 400 / frames,
            surface_us_max: 400,
            unasked: 6,
            asked: 0,
            path: OverlayPath::D3d11,
            present_us_mean: 0,
            present_us_max: 0,
            gaps_16_7ms: frames - 1,
            gaps_33ms: 0,
        }]
    );
}

#[test]
fn a_window_waits_for_10_seconds_when_frames_come_fast() {
    let start = Instant::now();
    let mut window = CostWindow::new();
    for frame in 0..CostWindow::MIN_FRAMES * 2 {
        let now = start + Duration::from_millis(frame);
        assert_eq!(window.note(PresentSample { before: micros(50), asked: 1, ..present_at(now) }), None);
    }

    let last =
        PresentSample { before: micros(50), surface: micros(10), asked: 1, ..present_at(start + CostWindow::MIN_SPAN) };
    let line = window.note(last).unwrap();

    assert_eq!(line.frames, CostWindow::MIN_FRAMES * 2 + 1);
    assert_eq!(line.asked, CostWindow::MIN_FRAMES * 2 + 1);
    assert_eq!(line.before_us_mean, 50);
    // The next window starts empty.
    assert_eq!(window.note(present_at(start + CostWindow::MIN_SPAN * 2)), None);
}

#[test]
fn the_line_counts_long_gaps() {
    let mut window = CostWindow::new();
    let mut now = Instant::now();
    // The first present has none before it.
    window.note(present_at(now));
    for gap in [16_600, 16_700, 32_900, 33_000] {
        now += micros(gap);
        window.note(present_at(now));
    }

    let line = window.set_path(OverlayPath::D3d12).unwrap();

    assert_eq!((line.frames, line.gaps_16_7ms, line.gaps_33ms), (5, 3, 1));
}

#[test]
fn a_gap_over_the_edge_of_two_windows_is_counted_once() {
    let mut window = CostWindow::new();
    let (first, end) = full_window(&mut window, Instant::now());
    let (second, _) = full_window(&mut window, end + Duration::from_millis(40));

    assert_eq!(first.gaps_33ms, 0);
    assert_eq!(second.gaps_33ms, 1);
    assert_eq!(second.gaps_16_7ms, CostWindow::MIN_FRAMES);
}

#[test]
fn the_line_has_the_time_in_present() {
    let start = Instant::now();
    let mut window = CostWindow::new();
    window.note(PresentSample { inside: micros(100), ..present_at(start) });
    window.note(PresentSample { inside: micros(300), ..present_at(start) });

    let line = window.set_path(OverlayPath::D3d12).unwrap();

    assert_eq!((line.present_us_mean, line.present_us_max), (200, 300));
}

#[test]
fn a_change_of_path_ends_the_window_early() {
    let start = Instant::now();
    let mut window = CostWindow::new();
    // Before the first present there is no window to end.
    assert_eq!(window.set_path(OverlayPath::D3d12), None);
    window.note(present_at(start));
    assert_eq!(window.set_path(OverlayPath::D3d12), None);

    let line = window.set_path(OverlayPath::D3d11).unwrap();

    assert_eq!((line.path.name(), line.frames), ("d3d12", 1));
    window.note(present_at(start + Duration::from_millis(40)));
    let next = window.set_path(OverlayPath::D3d12).unwrap();
    assert_eq!((next.path.name(), next.frames, next.gaps_33ms), ("d3d11", 1, 1));
}

#[test]
fn a_present_is_not_timed_without_amml_perf() {
    let cost = PresentCost::new();

    let since = cost.begin_frame();
    cost.end_frame(since, || panic!("the path is read only for a timed present"));

    assert_eq!(since, None);
}
