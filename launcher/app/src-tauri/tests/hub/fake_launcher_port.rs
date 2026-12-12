use amml_launcher_app_lib::hub::LauncherPort;
use amml_launcher_bridge::{BridgeError, DataModeView, InstanceView};
use amml_launcher_core::LaunchState;
use std::sync::Mutex;

// A launcher port that lists fixed instances, answers each launch with one set result and records the names launched.
pub struct FakeLauncherPort {
    instances: Vec<InstanceView>,
    result: Mutex<Option<Result<LaunchState, BridgeError>>>,
    launched: Mutex<Vec<String>>,
}

impl FakeLauncherPort {
    pub fn new(instances: Vec<InstanceView>, result: Result<LaunchState, BridgeError>) -> Self {
        Self { instances, result: Mutex::new(Some(result)), launched: Mutex::new(Vec::new()) }
    }

    pub fn view(name: &str, folder: &str, running: bool) -> InstanceView {
        InstanceView {
            name: name.to_owned(),
            folder: folder.to_owned(),
            game: "1.26.70.03".to_owned(),
            preview: false,
            amml_version: Some("26.70.1".to_owned()),
            amml_local: false,
            amml_installed: true,
            mod_count: 3,
            data_mode: DataModeView::Shared,
            data_dir: None,
            managed: true,
            running_since: running.then_some(10),
            last_played: None,
            update_count: 0,
        }
    }

    pub fn launched(&self) -> Vec<String> {
        self.launched.lock().unwrap().clone()
    }
}

impl LauncherPort for FakeLauncherPort {
    fn instances(&self) -> Result<Vec<InstanceView>, BridgeError> {
        Ok(self.instances.clone())
    }

    fn launch(&self, name: &str) -> Result<LaunchState, BridgeError> {
        self.launched.lock().unwrap().push(name.to_owned());
        self.result.lock().unwrap().take().unwrap_or(Err(BridgeError::Busy))
    }
}
