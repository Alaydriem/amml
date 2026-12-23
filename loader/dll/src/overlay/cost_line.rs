use super::OverlayPath;

/// One `perf` line of the overlay: the presents of a window, the mean and max time of `before_present` and of its
/// surface part (make, wrap, view, acquire, state save and copy window; the same parts on both paths) in
/// microseconds, and the surfaces made with no listener asking (`unasked`: made before the listeners, whether or not
/// one drew, which the loader cannot see) and on a listener's request (`asked`). Then the path, the mean and max time
/// in the original Present, and the gaps between presents of 16.7 ms or more and of 33 ms or more (the second are
/// also counted in the first). A gap starts at the time stamp taken at the end of `before_present` in one outermost
/// present of the bound chain, and ends at that of the next one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CostLine {
    pub frames: u64,
    pub before_us_mean: u64,
    pub before_us_max: u64,
    pub surface_us_mean: u64,
    pub surface_us_max: u64,
    pub unasked: u64,
    pub asked: u64,
    pub path: OverlayPath,
    pub present_us_mean: u64,
    pub present_us_max: u64,
    pub gaps_16_7ms: u64,
    pub gaps_33ms: u64,
}

impl CostLine {
    pub fn log(&self) {
        curia::info!("perf", {
            area: "overlay.present",
            frames: self.frames,
            before_us_mean: self.before_us_mean,
            before_us_max: self.before_us_max,
            surface_us_mean: self.surface_us_mean,
            surface_us_max: self.surface_us_max,
            unasked_surfaces: self.unasked,
            asked_surfaces: self.asked,
            path: self.path.name(),
            present_us_mean: self.present_us_mean,
            present_us_max: self.present_us_max,
            gaps_16_7ms: self.gaps_16_7ms,
            gaps_33ms: self.gaps_33ms
        });
    }
}
