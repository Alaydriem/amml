use crate::support::RecordingPoster;
use amml_launcher_analytics::{CommonProperties, InstallIdentity, PostHogClient, UsageEvent};
use serde_json::{Value, json};
use std::sync::Arc;

fn identity() -> InstallIdentity {
    InstallIdentity { id: "install-1".into(), install_date: "2026-12-01".into(), first_run: true }
}

fn common() -> CommonProperties {
    CommonProperties {
        app_version: "1.2.3".into(),
        built_on: "2026-12-10".into(),
        install_kind: "msi".into(),
        os_version: Some("10.0.26100".into()),
        is_debug: false,
    }
}

fn events(count: usize) -> Vec<UsageEvent> {
    (0..count).map(|_| UsageEvent::new("launcher_started")).collect()
}

fn client(host: &str, poster: &Arc<RecordingPoster>) -> PostHogClient {
    PostHogClient::new(host.into(), "phc_key".into(), poster.clone())
}

fn body(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

#[test]
fn sends_chunks_of_25() {
    let poster = Arc::new(RecordingPoster::new(0));
    let sent = client("https://eu.i.posthog.com", &poster).send(&events(60), &identity(), "s1", &common());
    let sizes: Vec<usize> =
        poster.posts().iter().map(|(_, text)| body(text)["batch"].as_array().unwrap().len()).collect();
    assert_eq!(sizes, vec![25, 25, 10]);
    assert_eq!(sent, 3);
}

#[test]
fn url_has_one_slash() {
    let poster = Arc::new(RecordingPoster::new(0));
    client("https://eu.i.posthog.com/", &poster).send(&events(30), &identity(), "s1", &common());
    let posts = poster.posts();
    assert_eq!(posts.len(), 2);
    assert!(posts.iter().all(|(url, _)| url == "https://eu.i.posthog.com/batch/"));
}

#[test]
fn body_carries_identity_and_common() {
    let poster = Arc::new(RecordingPoster::new(0));
    let event = UsageEvent::new("mods_installed").with("count", 2).with("app_version", "from-event");
    client("https://eu.i.posthog.com", &poster).send(std::slice::from_ref(&event), &identity(), "s1", &common());
    let parsed = body(&poster.posts()[0].1);
    assert_eq!(parsed["api_key"], "phc_key");
    let first = &parsed["batch"][0];
    assert_eq!(first["event"], "mods_installed");
    assert_eq!(first["distinct_id"], "install-1");
    assert_eq!(first["timestamp"], json!(event.timestamp));
    let properties = &first["properties"];
    assert_eq!(properties["count"], 2);
    assert_eq!(properties["app_version"], "1.2.3");
    assert_eq!(properties["built_on"], "2026-12-10");
    assert_eq!(properties["install_kind"], "msi");
    assert_eq!(properties["$os"], "Windows");
    assert_eq!(properties["$os_version"], "10.0.26100");
    assert_eq!(properties["is_debug"], false);
    assert_eq!(properties["first_run"], true);
    assert_eq!(properties["install_date"], "2026-12-01");
    assert_eq!(properties["session_id"], "s1");
    assert_eq!(properties["$lib"], "amml-launcher");
    assert_eq!(properties["$process_person_profile"], false);
}

#[test]
fn failed_chunk_does_not_stop_the_rest() {
    let poster = Arc::new(RecordingPoster::new(1));
    let sent = client("https://eu.i.posthog.com", &poster).send(&events(30), &identity(), "s1", &common());
    assert_eq!(poster.posts().len(), 2);
    assert_eq!(sent, 1);
}

#[test]
fn no_events_no_post() {
    let poster = Arc::new(RecordingPoster::new(0));
    let sent = client("https://eu.i.posthog.com", &poster).send(&[], &identity(), "s1", &common());
    assert!(poster.posts().is_empty());
    assert_eq!(sent, 0);
}
