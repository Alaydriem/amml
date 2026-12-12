use amml_launcher_analytics::{AnalyticsState, AnalyticsStore};

#[test]
fn missing_file_gives_defaults() {
    let dir = tempfile::tempdir().unwrap();
    let store = AnalyticsStore::new(dir.path().join("analytics.hcl"));
    assert_eq!(store.load(), AnalyticsState::defaults());
}

#[test]
fn bad_file_gives_defaults() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("analytics.hcl");
    std::fs::write(&path, "enabled = \"yes\" {{{").unwrap();
    assert_eq!(AnalyticsStore::new(path).load(), AnalyticsState::defaults());
}

#[test]
fn saved_state_loads_back_off() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("nested").join("analytics.hcl");
    let state = AnalyticsState {
        enabled: false,
        install_id: Some("abc".to_string()),
        install_date: Some("2026-12-10".to_string()),
        last_version: Some("26.70.1".to_string()),
    };
    AnalyticsStore::new(path.clone()).save(&state).unwrap();
    assert_eq!(AnalyticsStore::new(path).load(), state);
}
