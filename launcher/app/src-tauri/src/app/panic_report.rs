use amml_launcher_analytics::{AnalyticsService, UsageEvent};
use std::panic::PanicHookInfo;
use std::sync::Arc;
use std::time::Duration;

// Reports a panic as a usage event after the previous panic hook ran.
pub struct PanicReport;

impl PanicReport {
    const SEND_LIMIT: Duration = Duration::from_secs(2);
    const PATH_PARTS: usize = 3;

    pub fn install(service: Arc<AnalyticsService>) {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            previous(info);
            service.track(Self::event(info));
            service.flush_within(Self::SEND_LIMIT);
        }));
    }

    // The last three parts of a source path, joined with `/`: never a drive, a user or a build machine folder.
    pub fn short_path(path: &str) -> String {
        let parts: Vec<&str> =
            path.split(['\\', '/']).filter(|part| !part.is_empty() && !part.ends_with(':')).collect();
        parts[parts.len().saturating_sub(Self::PATH_PARTS)..].join("/")
    }

    // the place and the thread of a panic; never its message
    fn event(info: &PanicHookInfo<'_>) -> UsageEvent {
        let (file, line) = info
            .location()
            .map(|place| (Self::short_path(place.file()), place.line()))
            .unwrap_or(("unknown".to_string(), 0));
        let thread = std::thread::current().name().unwrap_or("unnamed").to_string();
        UsageEvent::new("launcher_panicked").with("file", file).with("line", line).with("thread", thread)
    }
}
