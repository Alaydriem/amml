use super::{InstanceListing, LaunchFlight, LaunchStart, LauncherPort};
use amml_hub_protocol::{CallFailure, CallReply, ControlGroup, ControlKind, ControlSpec, ControlState};
use amml_launcher_bridge::BridgeError;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

// The launcher's controls: one that starts each instance and one that starts the default instance. Past
// `MAX_INSTANCES` instances, in the order of the list, an instance has no control.
pub struct InstanceControls<P: LauncherPort> {
    port: Arc<P>,
    flights: LaunchFlight,
    listing: Mutex<InstanceListing>,
    catalog_version: AtomicU64,
    state_version: AtomicU64,
}

impl<P: LauncherPort> InstanceControls<P> {
    // one group of the hub holds 64 controls, and one of them is the default
    pub const MAX_INSTANCES: usize = 63;
    // the longest label the hub keeps for the launcher
    const MAX_LABEL_CHARS: usize = 96;
    const LIST_EVERY: Duration = Duration::from_secs(2);
    // the longest a launch shows as starting
    const LAUNCH_LIMIT: Duration = Duration::from_secs(120);
    const GROUP_NAME: &'static str = "AMML Launcher";
    const ACCENT: &'static str = "#BB8DFA";
    const DEFAULT_ID: &'static str = "launch_default";
    const DEFAULT_LABEL: &'static str = "Default";
    const ID_PREFIX: &'static str = "launch:";
    const LAUNCH_SVG: &'static str = include_str!("symbols/launch.svg");
    const LAUNCH_ON_SVG: &'static str = include_str!("symbols/launch_on.svg");
    const STARTING_SVG: &'static str = include_str!("symbols/launch_starting.svg");
    const DEFAULT_SVG: &'static str = include_str!("symbols/default.svg");
    const DEFAULT_ON_SVG: &'static str = include_str!("symbols/default_on.svg");

    pub fn new(port: Arc<P>) -> InstanceControls<P> {
        InstanceControls {
            port,
            flights: LaunchFlight::new(Self::LAUNCH_LIMIT),
            listing: Mutex::new(InstanceListing::default()),
            catalog_version: AtomicU64::new(1),
            state_version: AtomicU64::new(1),
        }
    }

    pub fn new_shared(port: Arc<P>) -> Arc<InstanceControls<P>> {
        Arc::new(Self::new(port))
    }

    pub fn catalog_version(&self) -> u64 {
        self.keep_current();
        self.catalog_version.load(Ordering::SeqCst)
    }

    pub fn state_version(&self) -> u64 {
        self.keep_current();
        self.state_version.load(Ordering::SeqCst)
    }

    pub fn group(&self, mod_id: &str) -> ControlGroup {
        self.keep_current();
        let listing = self.lock();
        let default_starts = listing.default.as_ref().is_some_and(|(name, _)| self.flights.contains(name));
        let mut default = Self::spec(
            Self::DEFAULT_ID.to_owned(),
            Self::DEFAULT_LABEL.to_owned(),
            if default_starts { Self::STARTING_SVG } else { Self::DEFAULT_SVG },
            Self::DEFAULT_ON_SVG,
        );
        default.target = listing.default.as_ref().map(|(name, _)| format!("{}{name}", Self::ID_PREFIX));
        let mut controls = vec![default];
        controls.extend(listing.instances.iter().map(|(name, _)| {
            Self::spec(
                format!("{}{name}", Self::ID_PREFIX),
                name.chars().take(Self::MAX_LABEL_CHARS).collect(),
                if self.flights.contains(name) { Self::STARTING_SVG } else { Self::LAUNCH_SVG },
                Self::LAUNCH_ON_SVG,
            )
        }));
        ControlGroup { mod_id: mod_id.to_owned(), name: Self::GROUP_NAME.to_owned(), icon_png: None, controls }
    }

    pub fn states(&self, mod_id: &str) -> Vec<ControlState> {
        let listing = self.lock();
        let default = match &listing.default {
            Some((name, running)) => self.state(mod_id, Self::DEFAULT_ID.to_owned(), name, *running),
            None => ControlState {
                mod_id: mod_id.to_owned(),
                control: Self::DEFAULT_ID.to_owned(),
                on: false,
                text: None,
                available: false,
            },
        };
        let instances = listing
            .instances
            .iter()
            .map(|(name, running)| self.state(mod_id, format!("{}{name}", Self::ID_PREFIX), name, *running));
        std::iter::once(default).chain(instances).collect()
    }

    // Answers at once: the launch runs on a thread of its own. A press on an instance that runs or starts does
    // nothing.
    pub fn press(self: &Arc<Self>, control: &str) -> CallReply {
        // a launch holds the list back, so the list is read again only while none runs
        if self.flights.is_empty() {
            self.read();
        }
        let (name, running) = {
            let listing = self.lock();
            let target = match control {
                Self::DEFAULT_ID => listing.default.clone(),
                _ => control
                    .strip_prefix(Self::ID_PREFIX)
                    .and_then(|name| Some((name.to_owned(), listing.running(name)?))),
            };
            let Some(target) = target else {
                return CallReply::Failed(CallFailure::NotFound);
            };
            target
        };
        if running {
            return CallReply::Done;
        }
        let ticket = match self.flights.start(&name) {
            LaunchStart::Started(ticket) => ticket,
            LaunchStart::InFlight => return CallReply::Done,
            LaunchStart::Full => return CallReply::Failed(CallFailure::Busy),
        };
        self.changed();
        let controls = Arc::clone(self);
        let launched = name.clone();
        let spawned = std::thread::Builder::new().name("launcher-press".to_string()).spawn(move || {
            controls.port.launch_from_control(&launched);
            // the list is read before the flight ends, so the control goes from starting to running in one step
            controls.read();
            controls.flights.finish(&launched, ticket);
            controls.changed();
        });
        match spawned {
            Ok(_) => CallReply::Done,
            Err(error) => {
                curia::error!("the launch thread did not start", { error: error.to_string() });
                self.flights.finish(&name, ticket);
                self.changed();
                CallReply::Failed(CallFailure::Busy)
            }
        }
    }

    fn state(&self, mod_id: &str, control: String, name: &str, running: bool) -> ControlState {
        let starting = self.flights.contains(name);
        let text = match (starting, running) {
            (true, _) => "Starting",
            (false, true) => "Running",
            (false, false) => "Stopped",
        };
        ControlState {
            mod_id: mod_id.to_owned(),
            control,
            on: running && !starting,
            text: Some(text.to_owned()),
            available: true,
        }
    }

    fn spec(id: String, label: String, icon: &str, icon_on: &str) -> ControlSpec {
        ControlSpec {
            id,
            label,
            kind: ControlKind::Toggle,
            icon: Some(icon.to_owned()),
            icon_on: Some(icon_on.to_owned()),
            accent: Some(Self::ACCENT.to_owned()),
            target: None,
        }
    }

    fn changed(&self) {
        self.catalog_version.fetch_add(1, Ordering::SeqCst);
        self.state_version.fetch_add(1, Ordering::SeqCst);
    }

    // Reads the list when the last read is old and a client can be there. While a launch runs the list waits for it, so it is not asked then:
    // the hub would not hear of the launch until it ended.
    fn keep_current(&self) {
        if self.flights.expire() {
            self.changed();
        }
        {
            let listing = self.lock();
            let waits = listing.read_at.is_some()
                && (!self.flights.is_empty() || listing.read_at.is_some_and(|at| at.elapsed() < Self::LIST_EVERY));
            if waits {
                return;
            }
        }
        if self.port.controls_wanted() {
            self.read();
        }
    }

    // the lock is not held while the launcher lists, so a press never waits for another reader
    fn read(&self) {
        self.lock().read_at = Some(Instant::now());
        let listed = match self.port.runs() {
            Ok(listed) => listed,
            Err(error) => {
                self.log_once(Some(error.to_string()));
                return;
            }
        };
        let mut instances = listed.runs;
        let (default, fault) = match self.port.default_instance() {
            Ok(default) => (Some(default), listed.fault),
            // none set
            Err(BridgeError::Unavailable(_)) => (None, listed.fault),
            Err(error) => (None, Some(error.to_string())),
        };
        // the default is looked for in the full list: it may be an instance that has no control of its own
        let default = default.and_then(|default| instances.iter().find(|(name, _)| *name == default).cloned());
        instances.truncate(Self::MAX_INSTANCES);
        self.log_once(fault);
        let mut listing = self.lock();
        let names_changed = !listing.instances.iter().map(|(name, _)| name).eq(instances.iter().map(|(name, _)| name));
        // the default control names its instance, so a new default is a new catalog too
        let default_changed = listing.default.as_ref().map(|(name, _)| name) != default.as_ref().map(|(name, _)| name);
        if names_changed || default_changed {
            self.catalog_version.fetch_add(1, Ordering::SeqCst);
        }
        if listing.instances != instances || listing.default != default {
            listing.instances = instances;
            listing.default = default;
            self.state_version.fetch_add(1, Ordering::SeqCst);
        }
    }

    // the list is read every few seconds, so a failure that stays is logged one time
    fn log_once(&self, fault: Option<String>) {
        if self.lock().tells(fault.clone()) {
            curia::warn!("the instances were not read for the controls", { error: fault.unwrap_or_default() });
        }
    }

    fn lock(&self) -> MutexGuard<'_, InstanceListing> {
        self.listing.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}
