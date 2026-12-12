use amml_launcher_analytics::{AnalyticsState, InstallIdentity};

fn state(id: Option<&str>, date: Option<&str>) -> AnalyticsState {
    AnalyticsState {
        install_id: id.map(str::to_string),
        install_date: date.map(str::to_string),
        ..AnalyticsState::defaults()
    }
}

#[test]
fn stored_id_is_kept() {
    let identity = InstallIdentity::resolve(&state(Some("abc"), Some("2026-01-02")), false, "2026-12-10");
    assert_eq!(
        identity,
        InstallIdentity { id: "abc".to_string(), install_date: "2026-01-02".to_string(), first_run: false }
    );
}

#[test]
fn upgrade_is_not_first_run() {
    let identity = InstallIdentity::resolve(&state(None, None), true, "2026-12-10");
    assert!(!identity.first_run);
    assert_eq!(identity.install_date, "2026-12-10");
    let parsed = uuid::Uuid::parse_str(&identity.id).unwrap();
    assert_eq!(parsed.get_version_num(), 4);
}

#[test]
fn new_install_is_first_run() {
    assert!(InstallIdentity::resolve(&state(None, None), false, "2026-12-10").first_run);
}

#[test]
fn stored_id_without_date_gets_today() {
    let identity = InstallIdentity::resolve(&state(Some("abc"), None), false, "2026-12-10");
    assert_eq!(identity.install_date, "2026-12-10");
    assert!(!identity.first_run);
}
