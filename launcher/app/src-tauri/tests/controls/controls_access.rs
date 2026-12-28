use amml_hub::{GateEntry, GateState, GateVerdict, HubGate};
use amml_launcher_app_lib::agents::AgentAccess;
use amml_launcher_app_lib::controls::ControlsAccess;
use keyring_core::{CredentialStore, mock::Store};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

const URL: &str = "ws://127.0.0.1:28250/controls";
const LAUNCHER: &str = r"C:\Program Files\AMML Launcher\amml-launcher-app.exe";

struct Fixture {
    store: Arc<CredentialStore>,
    access: ControlsAccess,
}

impl Fixture {
    fn new() -> Fixture {
        let store = Store::new().unwrap();
        keyring_core::set_default_store(store.clone());
        Fixture { store, access: ControlsAccess::new(URL.to_string(), LAUNCHER.to_string()) }
    }

    fn state(&self) -> GateState {
        GateEntry::read_user(&self.store, GateEntry::CONTROLS_USER).unwrap()
    }
}

#[test]
fn the_controls_secret_and_the_agent_secret_are_different_entries() {
    let fixture = Fixture::new();
    fixture.access.set_enabled(true).unwrap();
    assert!(GateEntry::read(&fixture.store).is_none());

    let agents = AgentAccess::new("http://127.0.0.1:28250/mcp".to_string());
    agents.set_enabled(true).unwrap();
    let agent = GateEntry::read(&fixture.store).unwrap();
    assert_ne!(agent.secret, fixture.state().secret);

    let controls = fixture.state().secret;
    agents.rotate().unwrap();
    agents.set_enabled(false).unwrap();
    assert_eq!(fixture.state().secret, controls);
    assert!(fixture.state().enabled);
}

#[test]
fn rotate_keeps_the_switch() {
    let fixture = Fixture::new();
    fixture.access.set_enabled(true).unwrap();
    let first = fixture.state().secret;
    assert!(fixture.access.rotate().unwrap().enabled);
    assert_ne!(fixture.state().secret, first);
    assert!(fixture.state().enabled);

    fixture.access.set_enabled(false).unwrap();
    let second = fixture.state().secret;
    let off = fixture.access.rotate().unwrap();
    assert!(!off.enabled);
    assert!(off.pairing.is_none());
    assert_ne!(fixture.state().secret, second);
    assert!(!fixture.state().enabled);
}

#[test]
fn the_pairing_text_is_one_line_of_json_and_present_only_while_on() {
    let fixture = Fixture::new();
    assert!(fixture.access.status().unwrap().pairing.is_none());
    let view = fixture.access.set_enabled(true).unwrap();
    let pairing = view.pairing.unwrap();
    assert!(!pairing.contains('\n'));
    let value: serde_json::Value = serde_json::from_str(&pairing).unwrap();
    assert_eq!(value, serde_json::json!({"url": URL, "secret": fixture.state().secret, "launcher": LAUNCHER}));
    assert!(fixture.access.set_enabled(false).unwrap().pairing.is_none());
}

#[test]
fn the_controls_gate_passes_only_the_controls_secret() {
    let fixture = Fixture::new();
    let gate = HubGate::controls(fixture.store.clone(), Duration::ZERO);
    let agents = HubGate::new(fixture.store.clone(), Duration::ZERO);
    fixture.access.set_enabled(true).unwrap();
    let header = format!("Bearer {}", fixture.state().secret);
    assert_eq!(gate.verdict(Some(&header)), GateVerdict::Pass);
    assert_eq!(agents.verdict(Some(&header)), GateVerdict::Off);
    fixture.access.set_enabled(false).unwrap();
    assert_eq!(gate.verdict(Some(&header)), GateVerdict::Off);
}

#[test]
fn a_packaged_launcher_is_paired_by_its_alias() {
    let exe = Path::new(r"C:\Program Files\WindowsApps\pkg_1.0\amml-launcher-app.exe");
    let local = Path::new(r"C:\Users\me\AppData\Local");
    assert_eq!(
        ControlsAccess::launcher_path(true, exe, Some(local)),
        r"C:\Users\me\AppData\Local\Microsoft\WindowsApps\amml-launcher-app.exe"
    );
    assert_eq!(ControlsAccess::launcher_path(false, exe, Some(local)), exe.display().to_string());
    assert_eq!(ControlsAccess::launcher_path(true, exe, None), exe.display().to_string());
}
