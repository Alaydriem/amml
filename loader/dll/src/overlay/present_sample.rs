use std::time::{Duration, Instant};

/// The times and surface counts of one present: `before_present` ended at `now` and took `before`, its surface part
/// `surface`; the original Present took `inside`; `unasked` and `asked` are the surfaces the frame made with no
/// request and on request.
#[derive(Clone, Copy, Debug)]
pub struct PresentSample {
    pub now: Instant,
    pub before: Duration,
    pub surface: Duration,
    pub inside: Duration,
    pub unasked: u64,
    pub asked: u64,
}
