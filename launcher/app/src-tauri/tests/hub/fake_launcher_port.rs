use amml_launcher_app_lib::hub::LauncherPort;
use amml_launcher_bridge::{BridgeError, DataModeView, InstanceRuns, InstanceView};
use amml_launcher_core::LaunchState;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};

// A launcher port that lists fixed instances, answers each launch with one set result and records the names launched.
// A launch from a control can be held until the test lets it end.
pub struct FakeLauncherPort {
    instances: Vec<InstanceView>,
    result: Mutex<Option<Result<LaunchState, BridgeError>>>,
    launched: Mutex<Vec<String>>,
    default: Mutex<Option<String>>,
    held: Mutex<Option<Receiver<()>>>,
    wanted: AtomicBool,
    listed: AtomicUsize,
}

impl FakeLauncherPort {
    pub fn new(instances: Vec<InstanceView>, result: Result<LaunchState, BridgeError>) -> Self {
        Self {
            instances,
            result: Mutex::new(Some(result)),
            launched: Mutex::new(Vec::new()),
            default: Mutex::new(None),
            held: Mutex::new(None),
            wanted: AtomicBool::new(true),
            listed: AtomicUsize::new(0),
        }
    }

    // whether a client of the controls can be there
    pub fn want_controls(&self, wanted: bool) {
        self.wanted.store(wanted, Ordering::SeqCst);
    }

    // how often the controls listed the instances
    pub fn listed(&self) -> usize {
        self.listed.load(Ordering::SeqCst)
    }

    pub fn with_default(self, name: &str) -> Self {
        self.set_default(Some(name));
        self
    }

    pub fn set_default(&self, name: Option<&str>) {
        *self.default.lock().unwrap() = name.map(str::to_owned);
    }

    // each launch from a control waits until the sender sends or is dropped
    pub fn hold(&self) -> Sender<()> {
        let (release, held) = channel();
        *self.held.lock().unwrap() = Some(held);
        release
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

    fn runs(&self) -> Result<InstanceRuns, BridgeError> {
        self.listed.fetch_add(1, Ordering::SeqCst);
        let runs = self.instances.iter().map(|view| (view.name.clone(), view.running_since.is_some())).collect();
        Ok(InstanceRuns { runs, fault: None })
    }

    fn controls_wanted(&self) -> bool {
        self.wanted.load(Ordering::SeqCst)
    }

    fn default_instance(&self) -> Result<String, BridgeError> {
        self.default.lock().unwrap().clone().ok_or_else(|| BridgeError::Unavailable("a default instance".to_owned()))
    }

    fn launch_from_control(&self, name: &str) {
        self.launched.lock().unwrap().push(name.to_owned());
        let held = self.held.lock().unwrap().take();
        if let Some(held) = held {
            let _ = held.recv();
        }
    }
}
