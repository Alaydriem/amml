use amml_launcher_analytics::{AnalyticsService, UsageEvent};
use amml_launcher_bridge::{BridgeError, JobKind, UsageReporter};
use amml_launcher_core::{InstanceReader, InstanceState, LauncherPaths, ModSource};
use std::sync::Arc;

// Reads the facts a usage event needs from disk and queues the event. Reading never fails: an instance that cannot be
// read is none.
pub struct AppUsage {
    analytics: Arc<AnalyticsService>,
    paths: LauncherPaths,
}

impl AppUsage {
    pub fn new(analytics: Arc<AnalyticsService>, paths: LauncherPaths) -> AppUsage {
        AppUsage { analytics, paths }
    }

    pub fn instance(&self, name: &str) -> Option<InstanceState> {
        let folder = self.paths.checked_instance(name).ok()?;
        InstanceReader::read(&folder).ok()
    }

    // the instance a job works in; a new instance is the one named by the job
    pub fn job_instance(&self, kind: &JobKind) -> Option<InstanceState> {
        match kind {
            JobKind::CreateInstance { name, .. } => self.instance(name),
            other => self.instance(other.instance()?),
        }
    }

    pub fn mod_source(&self, name: &str, id: &str) -> Option<ModSource> {
        let state = self.instance(name)?;
        state.mods.iter().find(|installed| installed.id.as_str() == id).map(|installed| installed.source.clone())
    }

    pub fn track(&self, event: UsageEvent) {
        self.analytics.track(event);
    }

    pub fn page_viewed(&self, route: &str, locale: &str) {
        if let Some(event) = UsageReporter::page_viewed(route, locale) {
            self.track(event);
        }
    }

    // `before` is the instance as it was before the launch
    pub fn launch_done(&self, before: Option<&InstanceState>, result: &Result<(), BridgeError>) {
        match (result, before) {
            (Ok(()), Some(instance)) => self.track(UsageReporter::launched(instance)),
            (Err(error), _) => self.track(UsageReporter::launch_failed(error)),
            (Ok(()), None) => {}
        }
    }

    pub fn mod_removed(&self, id: &str, source: Option<&ModSource>, result: &Result<(), BridgeError>) {
        if result.is_ok() {
            self.track(UsageReporter::mod_removed(id, source));
        }
    }

    pub fn mod_toggled(&self, id: &str, source: Option<&ModSource>, enabled: bool, result: &Result<(), BridgeError>) {
        if result.is_ok() {
            self.track(UsageReporter::mod_toggled(id, source, enabled));
        }
    }

    // a version that was not on disk is no removal
    pub fn version_removed(&self, version: &str, result: &Result<bool, BridgeError>) {
        if matches!(result, Ok(true)) {
            self.track(UsageReporter::version_removed(version));
        }
    }

    pub fn registry_added(&self, url: &str, result: &Result<(), BridgeError>) {
        if result.is_ok() {
            self.track(UsageReporter::registry_added(url));
        }
    }

    pub fn registry_removed(&self, base: &str, result: &Result<(), BridgeError>) {
        if result.is_ok() {
            self.track(UsageReporter::registry_removed(base));
        }
    }
}
