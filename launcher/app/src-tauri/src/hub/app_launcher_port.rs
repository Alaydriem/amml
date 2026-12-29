use super::LauncherPort;
use crate::app::{AppUsage, LauncherApp, Session};
use amml_hub::HubGate;
use amml_launcher_bridge::{BridgeError, InstanceRuns, InstanceView};
use amml_launcher_core::LaunchState;
use std::sync::Arc;
use tauri::AppHandle;

// The launcher node's way into the running app.
pub struct AppLauncherPort {
    app: AppHandle,
    session: Arc<Session>,
    usage: Arc<AppUsage>,
    controls_gate: Arc<HubGate>,
}

impl AppLauncherPort {
    pub fn new(
        app: AppHandle,
        session: Arc<Session>,
        usage: Arc<AppUsage>,
        controls_gate: Arc<HubGate>,
    ) -> AppLauncherPort {
        AppLauncherPort { app, session, usage, controls_gate }
    }

    pub fn new_shared(
        app: AppHandle,
        session: Arc<Session>,
        usage: Arc<AppUsage>,
        controls_gate: Arc<HubGate>,
    ) -> Arc<AppLauncherPort> {
        Arc::new(Self::new(app, session, usage, controls_gate))
    }
}

impl LauncherPort for AppLauncherPort {
    fn instances(&self) -> Result<Vec<InstanceView>, BridgeError> {
        self.session.instances()
    }

    fn launch(&self, name: &str) -> Result<LaunchState, BridgeError> {
        self.session.launch(name)
    }

    fn runs(&self) -> Result<InstanceRuns, BridgeError> {
        self.session.instance_runs()
    }

    // the gate that lets a client of `/controls` in; with access off there is none
    fn controls_wanted(&self) -> bool {
        self.controls_gate.docs_open()
    }

    fn default_instance(&self) -> Result<String, BridgeError> {
        self.session.default_instance()
    }

    fn launch_from_control(&self, name: &str) {
        LauncherApp::launch_unasked(&self.app, &self.session, &self.usage, Ok(name.to_owned()));
    }
}
