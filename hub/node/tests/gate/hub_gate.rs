use std::sync::Arc;
use std::time::Duration;

use amml_hub::{GateEntry, GateVerdict, HubGate};
use keyring_core::api::CredentialStoreApi;
use keyring_core::mock::{Cred, Store};
use keyring_core::{CredentialStore, Entry, Error};

const SECRET: &str = "s3cretTokenValue";

struct Fixture {
    store: Arc<Store>,
    entry: Entry,
}

impl Fixture {
    fn new() -> Fixture {
        let store = Store::new().unwrap();
        let entry = store.build(GateEntry::SERVICE, GateEntry::USER, None).unwrap();
        Fixture { store, entry }
    }

    fn write(&self, enabled: bool, secret: &str) {
        self.write_raw(&format!(r#"{{"enabled": {enabled}, "secret": "{secret}"}}"#));
    }

    fn write_raw(&self, text: &str) {
        self.entry.set_password(text).unwrap();
    }

    fn bearer(token: &str) -> String {
        format!("Bearer {token}")
    }

    fn gate(&self, cache_for: Duration) -> HubGate {
        let store: Arc<CredentialStore> = self.store.clone();
        HubGate::new(store, cache_for)
    }
}

#[test]
fn missing_entry_reads_as_off() {
    let fixture = Fixture::new();
    let gate = fixture.gate(HubGate::CACHE_FOR);
    assert_eq!(gate.verdict(Some(&Fixture::bearer(SECRET))), GateVerdict::Off);
    assert!(!gate.docs_open());
}

#[test]
fn disabled_entry_reads_as_off() {
    let fixture = Fixture::new();
    fixture.write(false, SECRET);
    let gate = fixture.gate(HubGate::CACHE_FOR);
    assert_eq!(gate.verdict(Some(&Fixture::bearer(SECRET))), GateVerdict::Off);
    assert!(!gate.docs_open());
}

#[test]
fn invalid_json_reads_as_off() {
    let fixture = Fixture::new();
    fixture.write_raw("not json");
    let gate = fixture.gate(HubGate::CACHE_FOR);
    assert_eq!(gate.verdict(Some(&Fixture::bearer(SECRET))), GateVerdict::Off);
    assert!(!gate.docs_open());
}

#[test]
fn unreadable_store_reads_as_off() {
    let fixture = Fixture::new();
    fixture.write(true, SECRET);
    let cred = fixture.entry.as_any().downcast_ref::<Cred>().unwrap();
    cred.set_error(Error::NoStorageAccess("locked".into()));
    let gate = fixture.gate(HubGate::CACHE_FOR);
    assert_eq!(gate.verdict(Some(&Fixture::bearer(SECRET))), GateVerdict::Off);
    assert!(!gate.docs_open());
}

#[test]
fn enabled_entry_with_empty_secret_reads_as_off() {
    let fixture = Fixture::new();
    fixture.write(true, "");
    let gate = fixture.gate(HubGate::CACHE_FOR);
    assert_eq!(gate.verdict(Some(&Fixture::bearer(""))), GateVerdict::Off);
    assert!(!gate.docs_open());
}

#[test]
fn right_bearer_passes() {
    let fixture = Fixture::new();
    fixture.write(true, SECRET);
    let gate = fixture.gate(HubGate::CACHE_FOR);
    assert_eq!(gate.verdict(Some(&Fixture::bearer(SECRET))), GateVerdict::Pass);
    assert!(gate.docs_open());
}

#[test]
fn missing_or_wrong_bearer_is_not_paired() {
    let fixture = Fixture::new();
    fixture.write(true, SECRET);
    let gate = fixture.gate(HubGate::CACHE_FOR);
    assert_eq!(gate.verdict(None), GateVerdict::NotPaired);
    assert_eq!(gate.verdict(Some("")), GateVerdict::NotPaired);
    assert_eq!(gate.verdict(Some("Bearer")), GateVerdict::NotPaired);
    assert_eq!(gate.verdict(Some(&Fixture::bearer(""))), GateVerdict::NotPaired);
    assert_eq!(gate.verdict(Some(&Fixture::bearer("wrong"))), GateVerdict::NotPaired);
    assert_eq!(gate.verdict(Some(&Fixture::bearer(&format!("{SECRET}x")))), GateVerdict::NotPaired);
    assert_eq!(gate.verdict(Some(SECRET)), GateVerdict::NotPaired);
    assert_eq!(gate.verdict(Some(&format!("Basic {SECRET}"))), GateVerdict::NotPaired);
}

#[test]
fn scheme_case_is_ignored_token_is_not() {
    let fixture = Fixture::new();
    fixture.write(true, SECRET);
    let gate = fixture.gate(HubGate::CACHE_FOR);
    assert_eq!(gate.verdict(Some(&format!("bearer {SECRET}"))), GateVerdict::Pass);
    assert_eq!(gate.verdict(Some(&Fixture::bearer(&SECRET.to_uppercase()))), GateVerdict::NotPaired);
    assert_eq!(gate.verdict(Some(&format!("Bearer  {SECRET}"))), GateVerdict::NotPaired);
}

#[test]
fn rotate_takes_effect_after_cache() {
    let fixture = Fixture::new();
    fixture.write(true, "old-secret");
    let gate = fixture.gate(Duration::from_millis(500));
    assert_eq!(gate.verdict(Some(&Fixture::bearer("old-secret"))), GateVerdict::Pass);
    fixture.write(true, "new-secret");
    assert_eq!(gate.verdict(Some(&Fixture::bearer("old-secret"))), GateVerdict::Pass);
    std::thread::sleep(Duration::from_millis(700));
    assert_eq!(gate.verdict(Some(&Fixture::bearer("old-secret"))), GateVerdict::NotPaired);
    assert_eq!(gate.verdict(Some(&Fixture::bearer("new-secret"))), GateVerdict::Pass);
}
