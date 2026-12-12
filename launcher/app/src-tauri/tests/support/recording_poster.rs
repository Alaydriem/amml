use amml_launcher_analytics::{AnalyticsError, EventPoster};
use std::sync::Mutex;

// Stores every post and sends nothing.
pub struct RecordingPoster {
    posts: Mutex<Vec<(String, String)>>,
}

impl RecordingPoster {
    pub fn new() -> RecordingPoster {
        RecordingPoster { posts: Mutex::new(Vec::new()) }
    }

    pub fn posts(&self) -> Vec<(String, String)> {
        self.posts.lock().unwrap().clone()
    }
}

impl EventPoster for RecordingPoster {
    fn post(&self, url: &str, body: &str) -> Result<(), AnalyticsError> {
        self.posts.lock().unwrap().push((url.to_string(), body.to_string()));
        Ok(())
    }
}
