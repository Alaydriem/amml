use amml_hub::{GateEntry, GateState, GateVerdict, HubGate};
use amml_launcher_app_lib::agents::AgentAccess;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use keyring_core::{CredentialStore, mock::Store};
use std::sync::Arc;
use std::time::Duration;

const URL: &str = "http://127.0.0.1:28250/mcp";

struct Fixture {
    store: Arc<CredentialStore>,
    access: AgentAccess,
}

impl Fixture {
    fn new() -> Fixture {
        let store = Store::new().unwrap();
        keyring_core::set_default_store(store.clone());
        Fixture { store, access: AgentAccess::new(URL.to_string()) }
    }

    fn state(&self) -> GateState {
        GateEntry::read(&self.store).unwrap()
    }
}

#[test]
fn first_enable_makes_a_32_byte_secret() {
    let fixture = Fixture::new();
    fixture.access.set_enabled(true).unwrap();
    let state = fixture.state();
    assert!(state.enabled);
    assert!(!state.secret.contains('='));
    assert_eq!(URL_SAFE_NO_PAD.decode(&state.secret).unwrap().len(), 32);
}

#[test]
fn disable_keeps_the_secret() {
    let fixture = Fixture::new();
    fixture.access.set_enabled(true).unwrap();
    let secret = fixture.state().secret;
    fixture.access.set_enabled(false).unwrap();
    let off = fixture.state();
    assert!(!off.enabled);
    assert_eq!(off.secret, secret);
    fixture.access.set_enabled(true).unwrap();
    assert_eq!(fixture.state().secret, secret);
}

#[test]
fn disable_with_no_entry_writes_nothing() {
    let fixture = Fixture::new();
    let view = fixture.access.set_enabled(false).unwrap();
    assert!(!view.enabled);
    assert!(GateEntry::read(&fixture.store).is_none());
}

#[test]
fn rotate_changes_the_secret() {
    let fixture = Fixture::new();
    fixture.access.set_enabled(true).unwrap();
    let before = fixture.state().secret;
    fixture.access.rotate().unwrap();
    let after = fixture.state();
    assert_ne!(after.secret, before);
    assert!(after.enabled);
}

#[test]
fn rotate_while_off_keeps_access_off() {
    let fixture = Fixture::new();
    fixture.access.set_enabled(true).unwrap();
    fixture.access.set_enabled(false).unwrap();
    let before = fixture.state().secret;
    let view = fixture.access.rotate().unwrap();
    assert!(!view.enabled);
    assert!(view.pairing_command.is_none());
    assert_ne!(fixture.state().secret, before);
}

#[test]
fn view_hides_pairing_text_when_off() {
    let fixture = Fixture::new();
    let fresh = fixture.access.status().unwrap();
    assert!(!fresh.enabled);
    assert_eq!(fresh.hub_url, URL);
    assert!(fresh.pairing_command.is_none() && fresh.pairing_json.is_none());
    fixture.access.set_enabled(true).unwrap();
    let off = fixture.access.set_enabled(false).unwrap();
    assert!(!off.enabled);
    assert!(off.pairing_command.is_none() && off.pairing_json.is_none());
    let on = fixture.access.set_enabled(true).unwrap();
    assert!(on.pairing_command.is_some() && on.pairing_json.is_some());
}

#[test]
fn pairing_command_matches_the_spec_text() {
    let fixture = Fixture::new();
    let view = fixture.access.set_enabled(true).unwrap();
    let secret = fixture.state().secret;
    assert_eq!(
        view.pairing_command.unwrap(),
        format!(
            "claude mcp add --transport http --scope user amml http://127.0.0.1:28250/mcp --header \"Authorization: Bearer {secret}\""
        )
    );
    let json: serde_json::Value = serde_json::from_str(&view.pairing_json.unwrap()).unwrap();
    assert_eq!(
        json,
        serde_json::json!({"mcpServers": {"amml": {"type": "http", "url": URL,
            "headers": {"Authorization": format!("Bearer {secret}")}}}})
    );
}

#[test]
fn a_gate_on_the_same_store_passes_the_new_secret() {
    let fixture = Fixture::new();
    let gate = HubGate::new(fixture.store.clone(), Duration::ZERO);
    assert_eq!(gate.verdict(Some("Bearer anything")), GateVerdict::Off);
    fixture.access.set_enabled(true).unwrap();
    let secret = fixture.state().secret;
    assert_eq!(gate.verdict(Some(&format!("Bearer {secret}"))), GateVerdict::Pass);
    fixture.access.rotate().unwrap();
    assert_eq!(gate.verdict(Some(&format!("Bearer {secret}"))), GateVerdict::NotPaired);
    fixture.access.set_enabled(false).unwrap();
    assert_eq!(gate.verdict(Some(&format!("Bearer {secret}"))), GateVerdict::Off);
}

#[test]
fn a_corrupt_entry_is_replaced_when_access_turns_on() {
    let fixture = Fixture::new();
    keyring_core::Entry::new(GateEntry::SERVICE, GateEntry::USER).unwrap().set_password("not json").unwrap();
    let status = fixture.access.status().unwrap();
    assert!(!status.enabled);
    assert!(status.pairing_command.is_none() && status.pairing_json.is_none());
    let view = fixture.access.set_enabled(true).unwrap();
    assert!(view.enabled);
    assert!(fixture.access.status().unwrap().enabled);
    assert!(fixture.state().enabled);
}

#[test]
fn a_corrupt_entry_is_replaced_by_rotate() {
    let fixture = Fixture::new();
    keyring_core::Entry::new(GateEntry::SERVICE, GateEntry::USER).unwrap().set_password("not json").unwrap();
    let view = fixture.access.rotate().unwrap();
    assert!(!view.enabled);
    assert!(!fixture.state().secret.is_empty());
}
