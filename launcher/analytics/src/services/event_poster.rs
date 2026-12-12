use crate::AnalyticsError;

// Sends one JSON body to one URL.
pub trait EventPoster: Send + Sync {
    fn post(&self, url: &str, body: &str) -> Result<(), AnalyticsError>;
}
