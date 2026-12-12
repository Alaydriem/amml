use crate::{AnalyticsError, EventPoster};
use std::time::Duration;

pub struct UreqPoster {
    agent: ureq::Agent,
}

impl UreqPoster {
    const TIMEOUT: Duration = Duration::from_secs(10);

    // A 10 second limit for the whole request and the launcher's user agent
    pub fn new() -> UreqPoster {
        let agent = ureq::Agent::config_builder()
            .timeout_global(Some(Self::TIMEOUT))
            .user_agent(format!("amml-launcher/{}", env!("CARGO_PKG_VERSION")))
            .build()
            .into();
        UreqPoster { agent }
    }
}

impl Default for UreqPoster {
    fn default() -> Self {
        Self::new()
    }
}

impl EventPoster for UreqPoster {
    fn post(&self, url: &str, body: &str) -> Result<(), AnalyticsError> {
        self.agent
            .post(url)
            .header("Content-Type", "application/json")
            .send(body)
            .map(|_| ())
            .map_err(|error| AnalyticsError::Post(error.to_string()))
    }
}
