use amml_launcher_analytics::AnalyticsService;
use std::sync::Arc;
use std::time::Duration;

// Sends the queued usage events on a fixed interval.
pub struct AnalyticsSchedule;

impl AnalyticsSchedule {
    pub const INTERVAL: Duration = Duration::from_secs(60);

    pub fn start(service: Arc<AnalyticsService>) -> std::io::Result<()> {
        std::thread::Builder::new().name("launcher-analytics".to_string()).spawn(move || {
            loop {
                std::thread::sleep(Self::INTERVAL);
                service.flush();
            }
        })?;
        Ok(())
    }
}
