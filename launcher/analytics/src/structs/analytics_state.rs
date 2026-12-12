// What the launcher keeps between runs for analytics.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnalyticsState {
    pub enabled: bool,
    pub install_id: Option<String>,
    pub install_date: Option<String>,
    pub last_version: Option<String>,
}

impl AnalyticsState {
    pub fn defaults() -> AnalyticsState {
        AnalyticsState { enabled: true, install_id: None, install_date: None, last_version: None }
    }
}
