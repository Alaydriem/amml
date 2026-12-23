use std::time::{Duration, Instant};

use super::{CostLine, OverlayPath, PresentSample};

/// The present times of one `perf` window. A window closes, and gives its line, at the first frame that makes it at
/// least `MIN_FRAMES` frames and `MIN_SPAN` long; the next window starts there. A change of path closes it early.
#[derive(Debug, Default)]
pub struct CostWindow {
    started: Option<Instant>,
    frames: u64,
    before: Duration,
    before_max: Duration,
    surface: Duration,
    surface_max: Duration,
    unasked: u64,
    asked: u64,
    inside: Duration,
    inside_max: Duration,
    gaps_16_7ms: u64,
    gaps_33ms: u64,
    path: OverlayPath,
    // The last present noted; kept over windows, so the gap at an edge counts in the next one.
    last: Option<Instant>,
}

impl CostWindow {
    pub const MIN_FRAMES: u64 = 600;
    pub const MIN_SPAN: Duration = Duration::from_secs(10);
    const LONG_GAP: Duration = Duration::from_micros(16_700);
    const VERY_LONG_GAP: Duration = Duration::from_micros(33_000);

    pub const fn new() -> Self {
        Self {
            started: None,
            frames: 0,
            before: Duration::ZERO,
            before_max: Duration::ZERO,
            surface: Duration::ZERO,
            surface_max: Duration::ZERO,
            unasked: 0,
            asked: 0,
            inside: Duration::ZERO,
            inside_max: Duration::ZERO,
            gaps_16_7ms: 0,
            gaps_33ms: 0,
            path: OverlayPath::D3d11,
            last: None,
        }
    }

    /// The path of the presents noted from here. Gives the line of the window a change of path ends.
    pub fn set_path(&mut self, path: OverlayPath) -> Option<CostLine> {
        if path == self.path {
            return None;
        }
        let line = (self.frames > 0).then(|| self.line());
        if line.is_some() {
            *self = Self { last: self.last, ..Self::new() };
        }
        self.path = path;
        line
    }

    /// Adds one present. Gives the line of a window that closes.
    pub fn note(&mut self, sample: PresentSample) -> Option<CostLine> {
        let PresentSample { now, before, surface, inside, unasked, asked } = sample;
        let started = *self.started.get_or_insert(now);
        self.frames += 1;
        self.before += before;
        self.before_max = self.before_max.max(before);
        self.surface += surface;
        self.surface_max = self.surface_max.max(surface);
        self.unasked += unasked;
        self.asked += asked;
        self.inside += inside;
        self.inside_max = self.inside_max.max(inside);
        if let Some(last) = self.last.replace(now) {
            let gap = now.saturating_duration_since(last);
            self.gaps_16_7ms += u64::from(gap >= Self::LONG_GAP);
            self.gaps_33ms += u64::from(gap >= Self::VERY_LONG_GAP);
        }
        if self.frames < Self::MIN_FRAMES || now.saturating_duration_since(started) < Self::MIN_SPAN {
            return None;
        }
        let line = self.line();
        *self = Self { started: Some(now), path: self.path, last: self.last, ..Self::new() };
        Some(line)
    }

    // The line of the window so far; it has at least one frame.
    fn line(&self) -> CostLine {
        CostLine {
            frames: self.frames,
            before_us_mean: Self::micros(self.before) / self.frames,
            before_us_max: Self::micros(self.before_max),
            surface_us_mean: Self::micros(self.surface) / self.frames,
            surface_us_max: Self::micros(self.surface_max),
            unasked: self.unasked,
            asked: self.asked,
            path: self.path,
            present_us_mean: Self::micros(self.inside) / self.frames,
            present_us_max: Self::micros(self.inside_max),
            gaps_16_7ms: self.gaps_16_7ms,
            gaps_33ms: self.gaps_33ms,
        }
    }

    fn micros(duration: Duration) -> u64 {
        u64::try_from(duration.as_micros()).unwrap_or(u64::MAX)
    }
}
