use crate::{JobKind, JobSnapshot, RegistryView};

// Where a running job and a registry refresh report. The app sends each snapshot and each registry list to the
// window as an event.
pub trait JobSink: Send + Sync + 'static {
    // a job was accepted and its work has not begun
    fn job_started(&self, _kind: &JobKind) {}

    // a job ended; its last snapshot has not gone out yet
    fn job_ended(&self, _kind: &JobKind, _last: &JobSnapshot) {}

    fn publish(&self, snapshot: &JobSnapshot);

    // the registry views of a refresh that ended
    fn registries(&self, views: &[RegistryView]);
}
