use crate::support::RecordingPoster;
use amml_launcher_analytics::{
    AnalyticsService, AnalyticsState, AnalyticsStore, CommonProperties, PostHogClient, UsageEvent,
};
use serde_json::Value;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

fn common() -> CommonProperties {
    CommonProperties {
        app_version: "1.2.3".into(),
        built_on: "2026-12-10".into(),
        install_kind: "msi".into(),
        os_version: None,
        is_debug: false,
    }
}

fn store(dir: &Path) -> AnalyticsStore {
    AnalyticsStore::new(dir.join("analytics.hcl"))
}

fn service_with(dir: &Path, poster: &Arc<RecordingPoster>, settings_existed: bool) -> Arc<AnalyticsService> {
    let client = PostHogClient::new("https://eu.i.posthog.com".into(), "phc_key".into(), poster.clone());
    AnalyticsService::new_shared(Some(client), store(dir), settings_existed, "2026-12-10", common())
}

fn service(dir: &Path, poster: &Arc<RecordingPoster>) -> Arc<AnalyticsService> {
    service_with(dir, poster, false)
}

fn batch(text: &str) -> Vec<Value> {
    let parsed: Value = serde_json::from_str(text).unwrap();
    parsed["batch"].as_array().unwrap().clone()
}

#[test]
fn no_key_tracks_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let service = AnalyticsService::new(None, store(dir.path()), false, "2026-12-10", common());
    for _ in 0..3 {
        service.track(UsageEvent::new("e"));
    }
    assert_eq!(service.queued(), 0);
}

#[test]
fn stored_off_tracks_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let mut state = AnalyticsState::defaults();
    state.enabled = false;
    store(dir.path()).save(&state).unwrap();
    let poster = Arc::new(RecordingPoster::new(0));
    let service = service(dir.path(), &poster);
    service.track(UsageEvent::new("e"));
    assert!(!service.is_enabled());
    assert_eq!(service.queued(), 0);
}

#[test]
fn flush_sends_queue() {
    let dir = tempfile::tempdir().unwrap();
    let poster = Arc::new(RecordingPoster::new(0));
    let service = service(dir.path(), &poster);
    for _ in 0..3 {
        service.track(UsageEvent::new("e"));
    }
    service.flush();
    let posts = poster.posts();
    assert_eq!(posts.len(), 1);
    assert_eq!(batch(&posts[0].1).len(), 3);
    assert_eq!(service.queued(), 0);
}

#[test]
fn queue_drops_oldest() {
    let dir = tempfile::tempdir().unwrap();
    let poster = Arc::new(RecordingPoster::new(0));
    let service = service(dir.path(), &poster);
    for number in 0..1005 {
        service.track(UsageEvent::new(&format!("e{number}")));
    }
    assert_eq!(service.queued(), AnalyticsService::MAX_QUEUE);
    service.flush();
    let posts = poster.posts();
    assert_eq!(batch(&posts[0].1)[0]["event"], "e5");
}

#[test]
fn turning_off_sends_toggle_then_stops() {
    let dir = tempfile::tempdir().unwrap();
    let poster = Arc::new(RecordingPoster::new(0));
    let service = service(dir.path(), &poster);
    service.set_enabled(false).unwrap();
    let posts = poster.posts();
    let last = batch(&posts.last().unwrap().1);
    let toggle = last.last().unwrap();
    assert_eq!(toggle["event"], "analytics_toggled");
    assert_eq!(toggle["properties"]["enabled"], false);
    assert_eq!(service.queued(), 0);
    assert!(!store(dir.path()).load().enabled);
    service.track(UsageEvent::new("e"));
    assert_eq!(service.queued(), 0);
    let again = AnalyticsService::new(None, store(dir.path()), true, "2026-12-10", common());
    assert!(!again.is_enabled());
}

#[test]
fn turning_on_tracks_toggle() {
    let dir = tempfile::tempdir().unwrap();
    let mut state = AnalyticsState::defaults();
    state.enabled = false;
    store(dir.path()).save(&state).unwrap();
    let poster = Arc::new(RecordingPoster::new(0));
    let service = service(dir.path(), &poster);
    service.set_enabled(true).unwrap();
    assert_eq!(service.queued(), 1);
    assert!(store(dir.path()).load().enabled);
    service.flush();
    let sent = batch(&poster.posts()[0].1);
    assert_eq!(sent[0]["event"], "analytics_toggled");
    assert_eq!(sent[0]["properties"]["enabled"], true);
}

#[test]
fn launcher_upgrade_rules() {
    let dir = tempfile::tempdir().unwrap();
    let poster = Arc::new(RecordingPoster::new(0));
    let mut state = AnalyticsState::defaults();
    state.last_version = Some("26.70.0".into());
    store(dir.path()).save(&state).unwrap();
    let service = service(dir.path(), &poster);
    let event = service.launcher_upgrade("26.70.1", true).unwrap();
    assert_eq!(event.name, "launcher_updated");
    assert_eq!(event.properties["from_version"], "26.70.0");
    assert_eq!(event.properties["to_version"], "26.70.1");
    assert_eq!(store(dir.path()).load().last_version.as_deref(), Some("26.70.1"));
    assert!(service.launcher_upgrade("26.70.1", true).is_none());

    let other = tempfile::tempdir().unwrap();
    let service = service_with(other.path(), &poster, true);
    let event = service.launcher_upgrade("26.70.1", true).unwrap();
    assert_eq!(event.properties["from_version"], "unknown");
    assert_eq!(store(other.path()).load().last_version.as_deref(), Some("26.70.1"));

    let fresh = tempfile::tempdir().unwrap();
    let service = service_with(fresh.path(), &poster, false);
    assert!(service.launcher_upgrade("26.70.1", false).is_none());
    let saved = store(fresh.path()).load();
    assert_eq!(saved.last_version.as_deref(), Some("26.70.1"));
    assert_eq!(saved.install_id.as_deref(), Some(service.identity().id.as_str()));
    assert!(saved.enabled);
}

#[test]
fn id_survives_restart() {
    let dir = tempfile::tempdir().unwrap();
    let poster = Arc::new(RecordingPoster::new(0));
    let first = service(dir.path(), &poster);
    assert!(first.identity().first_run);
    assert!(store(dir.path()).load().install_id.is_some());
    let second = service(dir.path(), &poster);
    assert_eq!(second.identity().id, first.identity().id);
    assert!(!second.identity().first_run);
}

#[test]
fn flush_after_turning_off_posts_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let poster = Arc::new(RecordingPoster::new(0));
    let service = service(dir.path(), &poster);
    service.set_enabled(false).unwrap();
    let posted = poster.posts().len();
    assert_eq!(posted, 1);
    service.flush();
    service.flush_within(Duration::from_millis(200));
    assert_eq!(poster.posts().len(), posted);
}

#[test]
fn flush_within_gives_up_on_a_slow_poster() {
    let dir = tempfile::tempdir().unwrap();
    let poster = Arc::new(RecordingPoster::slow(Duration::from_secs(5)));
    let service = service(dir.path(), &poster);
    service.track(UsageEvent::new("e"));
    let start = Instant::now();
    service.flush_within(Duration::from_millis(200));
    assert!(start.elapsed() < Duration::from_secs(1));
    assert_eq!(service.queued(), 0);
}

#[test]
fn flush_within_posts_with_a_fast_poster() {
    let dir = tempfile::tempdir().unwrap();
    let poster = Arc::new(RecordingPoster::new(0));
    let service = service(dir.path(), &poster);
    service.track(UsageEvent::new("e"));
    service.flush_within(Duration::from_secs(2));
    let posts = poster.posts();
    assert_eq!(posts.len(), 1);
    assert_eq!(batch(&posts[0].1).len(), 1);
}
