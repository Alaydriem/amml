use super::AppUsage;
use amml_launcher_analytics::IsoTime;
use amml_launcher_bridge::{JobKind, JobSink, JobSnapshot, RegistryView, UsageReporter};
use amml_launcher_core::InstanceState;
use std::panic::AssertUnwindSafe;
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter};

// Sends each job snapshot and each registry list to the window as an event, and reports each job to the usage
// service.
pub struct TauriJobSink {
    handle: AppHandle,
    usage: Arc<AppUsage>,
    // the instance as it was when the running job began
    before: Mutex<Option<InstanceState>>,
}

impl TauriJobSink {
    pub const EVENT: &'static str = "launcher://job";
    pub const REGISTRY_EVENT: &'static str = "launcher://registries";

    pub fn new(handle: AppHandle, usage: Arc<AppUsage>) -> TauriJobSink {
        TauriJobSink { handle, usage, before: Mutex::new(None) }
    }

    // The runner calls the hooks outside its own panic guard, so a panic stops here.
    fn guarded(hook: &str, work: impl FnOnce()) {
        if std::panic::catch_unwind(AssertUnwindSafe(work)).is_err() {
            curia::warn!("a usage hook panicked", { hook: hook });
        }
    }

    fn held(&self) -> std::sync::MutexGuard<'_, Option<InstanceState>> {
        self.before.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

impl JobSink for TauriJobSink {
    fn job_started(&self, kind: &JobKind) {
        Self::guarded("job_started", || {
            *self.held() = self.usage.job_instance(kind);
        });
    }

    fn job_ended(&self, kind: &JobKind, last: &JobSnapshot) {
        Self::guarded("job_ended", || {
            let before = self.held().take();
            let after = self.usage.job_instance(kind);
            for event in UsageReporter::job_ended(kind, last, before.as_ref(), after.as_ref(), IsoTime::now_millis()) {
                self.usage.track(event);
            }
        });
    }

    fn publish(&self, snapshot: &JobSnapshot) {
        if let Err(error) = self.handle.emit(Self::EVENT, snapshot) {
            curia::warn!("a job snapshot was not sent to the window", { error: error.to_string() });
        }
    }

    fn registries(&self, views: &[RegistryView]) {
        if let Err(error) = self.handle.emit(Self::REGISTRY_EVENT, views) {
            curia::warn!("a registry list was not sent to the window", { error: error.to_string() });
        }
    }
}
