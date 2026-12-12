use amml_launcher_bridge::{JobKind, JobSink, JobSnapshot, RegistryView};
use std::sync::{Arc, Mutex};
use std::time::Instant;

// A sink that keeps every snapshot it is given, with the time it arrived, and every registry list it is sent.
#[derive(Clone, Default)]
pub struct RecordingSink {
    seen: Arc<Mutex<Vec<(Instant, JobSnapshot)>>>,
    registries: Arc<Mutex<Vec<Vec<RegistryView>>>>,
    calls: Arc<Mutex<Vec<String>>>,
}

impl RecordingSink {
    pub fn new() -> RecordingSink {
        RecordingSink::default()
    }

    pub fn snapshots(&self) -> Vec<JobSnapshot> {
        self.seen.lock().unwrap().iter().map(|(_, snapshot)| snapshot.clone()).collect()
    }

    pub fn count(&self) -> usize {
        self.seen.lock().unwrap().len()
    }

    // the hook calls and publishes in the order they came: `started`, `publish:<state>`, `ended:<state>`
    pub fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }

    pub fn registry_events(&self) -> Vec<Vec<RegistryView>> {
        self.registries.lock().unwrap().clone()
    }
}

impl JobSink for RecordingSink {
    fn job_started(&self, _kind: &JobKind) {
        self.calls.lock().unwrap().push("started".to_string());
    }

    fn job_ended(&self, _kind: &JobKind, last: &JobSnapshot) {
        self.calls.lock().unwrap().push(format!("ended:{:?}", last.state));
    }

    fn publish(&self, snapshot: &JobSnapshot) {
        self.calls.lock().unwrap().push(format!("publish:{:?}", snapshot.state));
        self.seen.lock().unwrap().push((Instant::now(), snapshot.clone()));
    }

    fn registries(&self, views: &[RegistryView]) {
        self.registries.lock().unwrap().push(views.to_vec());
    }
}
