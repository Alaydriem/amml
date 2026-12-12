use crate::support::RecordingPoster;
use amml_launcher_analytics::UsageEvent;
use amml_launcher_app_lib::app::AnalyticsSetup;
use amml_launcher_bridge::InstallKind;
use std::sync::Arc;

#[test]
fn no_key_gives_a_service_that_sends_nothing() {
    let root = tempfile::tempdir().unwrap();
    let poster = Arc::new(RecordingPoster::new());

    for key in [None, Some(""), Some("  ")] {
        let service = AnalyticsSetup::open_with(root.path(), &InstallKind::Standalone, key, None, poster.clone());
        service.track(UsageEvent::new("app_started"));
        service.flush();
        assert_eq!(service.queued(), 0);
    }
    assert!(poster.posts().is_empty());
}

#[test]
fn a_key_without_a_host_sends_nothing() {
    let root = tempfile::tempdir().unwrap();
    let poster = Arc::new(RecordingPoster::new());

    for host in [None, Some(""), Some("  ")] {
        let service = AnalyticsSetup::open_with(root.path(), &InstallKind::Nsis, Some("phc_key"), host, poster.clone());
        service.track(UsageEvent::new("app_started"));
        service.flush();
        assert_eq!(service.queued(), 0);
    }
    assert!(poster.posts().is_empty());
}

#[test]
fn a_given_host_is_used_and_the_state_file_sits_next_to_the_settings() {
    let root = tempfile::tempdir().unwrap();
    let poster = Arc::new(RecordingPoster::new());
    let service = AnalyticsSetup::open_with(
        root.path(),
        &InstallKind::Msix,
        Some("phc_key"),
        Some("https://eu.i.posthog.com/"),
        poster.clone(),
    );

    service.track(UsageEvent::new("app_started"));
    service.flush();

    assert_eq!(poster.posts()[0].0, "https://eu.i.posthog.com/batch/");
    assert!(root.path().join("launcher").join("analytics.hcl").is_file());
    assert!(!root.path().join("launcher").join("settings.hcl").exists());
}

#[test]
fn an_existing_settings_file_means_the_install_is_not_a_first_run() {
    let root = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(root.path().join("launcher")).unwrap();
    std::fs::write(root.path().join("launcher").join("settings.hcl"), "").unwrap();
    let poster = Arc::new(RecordingPoster::new());
    let service = AnalyticsSetup::open_with(
        root.path(),
        &InstallKind::Standalone,
        Some("phc_key"),
        Some("https://eu.i.posthog.com"),
        poster.clone(),
    );

    service.track(UsageEvent::new("app_started"));
    service.flush();

    assert!(poster.posts()[0].1.contains("\"first_run\":false"));
}
