use amml_launcher_analytics::{AnalyticsError, EventPoster};
use std::sync::Mutex;
use std::time::Duration;

// Stores every post; the first `failures` posts fail but are still stored.
pub struct RecordingPoster {
    posts: Mutex<Vec<(String, String)>>,
    failures: Mutex<usize>,
    delay: Duration,
}

impl RecordingPoster {
    pub fn new(failures: usize) -> RecordingPoster {
        RecordingPoster { posts: Mutex::new(Vec::new()), failures: Mutex::new(failures), delay: Duration::ZERO }
    }

    // Every post sleeps `delay` before it is stored.
    pub fn slow(delay: Duration) -> RecordingPoster {
        RecordingPoster { posts: Mutex::new(Vec::new()), failures: Mutex::new(0), delay }
    }

    pub fn posts(&self) -> Vec<(String, String)> {
        self.posts.lock().unwrap().clone()
    }
}

impl EventPoster for RecordingPoster {
    fn post(&self, url: &str, body: &str) -> Result<(), AnalyticsError> {
        std::thread::sleep(self.delay);
        self.posts.lock().unwrap().push((url.to_string(), body.to_string()));
        let mut failures = self.failures.lock().unwrap();
        if *failures > 0 {
            *failures -= 1;
            return Err(AnalyticsError::Post("down".into()));
        }
        Ok(())
    }
}
