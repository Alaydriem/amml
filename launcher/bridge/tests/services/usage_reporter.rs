use crate::support::Samples;
use amml_gdk::GdkError;
use amml_launcher_analytics::UsageEvent;
use amml_launcher_bridge::{BridgeError, FaultKindView, JobKind, JobStateView, UsageReporter};
use amml_launcher_core::{InstanceState, LauncherSettings, ModSource};
use serde_json::{Value, json};
use std::path::Path;

const OFFICIAL: &str = LauncherSettings::OFFICIAL_REGISTRY;
const AMML_ID: &str = "@alaydriem/amml";

fn root() -> &'static Path {
    Path::new("C:\\amml-root")
}

fn instance_with(mods: &[(&str, &str, ModSource)]) -> InstanceState {
    let mut state = Samples::instance(root(), "secret-instance");
    state.mods =
        mods.iter().map(|(id, version, source)| Samples::installed(id, Some(version), source.clone())).collect();
    state
}

fn official() -> ModSource {
    ModSource::Registry(OFFICIAL.to_string())
}

fn ended(kind: &JobKind, before: Option<&InstanceState>, after: Option<&InstanceState>) -> Vec<UsageEvent> {
    let last = Samples::snapshot(kind.slug(), JobStateView::Done, Vec::new(), None, 1_000);
    UsageReporter::job_ended(kind, &last, before, after, 3_500)
}

fn create(own_data: bool, mods: &[&str]) -> JobKind {
    JobKind::CreateInstance {
        name: "secret-instance".to_string(),
        game: "1.26.60.05".to_string(),
        preview: true,
        own_data,
        mods: mods.iter().map(|id| id.to_string()).collect(),
        copy_from: None,
    }
}

#[test]
fn instance_created_has_copied_settings_flag() {
    let mut kind = create(false, &[]);
    assert_eq!(prop(&ended(&kind, None, None)[0], "copied_settings"), &json!(false));
    if let JobKind::CreateInstance { copy_from, .. } = &mut kind {
        *copy_from = Some("secret-source".to_string());
    }

    let events = ended(&kind, None, None);

    assert_eq!(prop(&events[0], "copied_settings"), &json!(true));
    assert!(!format!("{:?}", events).contains("secret-source"));
}

#[test]
fn settings_copied_event_has_no_names() {
    let kind = JobKind::CopySettings { from: "secret-source".to_string(), to: "secret-target".to_string() };

    let events = ended(&kind, None, None);

    assert_eq!(events.len(), 1);
    assert_eq!(events[0].name, "settings_copied");
    assert_eq!(prop(&events[0], "duration_ms"), &json!(2_500));
    assert!(!format!("{:?}", events).contains("secret"));
}

fn install(ids: &[&str]) -> JobKind {
    JobKind::InstallMods { name: "secret-instance".to_string(), ids: ids.iter().map(|id| id.to_string()).collect() }
}

fn update(ids: &[&str]) -> JobKind {
    JobKind::UpdateMods { name: "secret-instance".to_string(), ids: ids.iter().map(|id| id.to_string()).collect() }
}

fn prop<'a>(event: &'a UsageEvent, key: &str) -> &'a Value {
    event.properties.get(key).unwrap_or_else(|| panic!("no {key} in {event:?}"))
}

#[test]
fn create_done_maps_to_instance_created() {
    let kind = create(true, &["@alaydriem/zoom", "@alaydriem/minimap"]);
    let uncached = Samples::snapshot(
        "create-instance",
        JobStateView::Done,
        vec![Samples::step("version-download-wanted", false)],
        None,
        1_000,
    );
    let events = UsageReporter::job_ended(&kind, &uncached, None, None, 3_500);

    assert_eq!(events.len(), 1);
    assert_eq!(events[0].name, "instance_created");
    assert_eq!(prop(&events[0], "game_version"), &json!("1.26.60.5"));
    assert_eq!(prop(&events[0], "preview"), &json!(true));
    assert_eq!(prop(&events[0], "own_data"), &json!(true));
    assert_eq!(prop(&events[0], "mod_count"), &json!(2));
    assert_eq!(prop(&events[0], "download_needed"), &json!(true));
    assert_eq!(prop(&events[0], "duration_ms"), &json!(2_500));

    let cached = Samples::snapshot(
        "create-instance",
        JobStateView::Done,
        vec![Samples::step("version-download-wanted", true)],
        None,
        1_000,
    );
    let events = UsageReporter::job_ended(&kind, &cached, None, None, 3_500);
    assert_eq!(prop(&events[0], "download_needed"), &json!(false));
}

#[test]
fn install_mods_one_event_per_mod() {
    let after = instance_with(&[("@alaydriem/zoom", "1.2.0", official()), ("@alaydriem/minimap", "0.4.1", official())]);

    let events = ended(&install(&["@alaydriem/zoom", "@alaydriem/minimap"]), None, Some(&after));

    assert_eq!(events.len(), 2);
    assert!(events.iter().all(|event| event.name == "mods_installed"));
    assert_eq!(prop(&events[0], "mod_id"), &json!("@alaydriem/zoom"));
    assert_eq!(prop(&events[0], "mod_version"), &json!("1.2.0"));
    assert_eq!(prop(&events[0], "source"), &json!("official"));
    assert_eq!(prop(&events[0], "flow"), &json!("add"));
    assert_eq!(prop(&events[0], "duration_ms"), &json!(2_500));
    assert_eq!(prop(&events[1], "mod_id"), &json!("@alaydriem/minimap"));
    assert_eq!(prop(&events[1], "mod_version"), &json!("0.4.1"));
}

#[test]
fn other_registry_shows_id_url_and_local_do_not() {
    let after = instance_with(&[
        ("@alaydriem/zoom", "1.0.0", ModSource::Registry("https://other.test/registry/".to_string())),
        ("@secret/linked", "1.0.0", ModSource::Url("https://example.test/private.zip".to_string())),
        ("@secret/disk", "1.0.0", ModSource::Local),
    ]);

    let events = ended(&install(&["@alaydriem/zoom", "@secret/linked", "@secret/disk"]), None, Some(&after));

    assert_eq!(prop(&events[0], "mod_id"), &json!("@alaydriem/zoom"));
    assert_eq!(prop(&events[0], "source"), &json!("registry"));
    assert_eq!(prop(&events[1], "mod_id"), &json!("unlisted"));
    assert_eq!(prop(&events[1], "source"), &json!("url"));
    assert_eq!(prop(&events[2], "mod_id"), &json!("unlisted"));
    assert_eq!(prop(&events[2], "source"), &json!("local"));
}

#[test]
fn update_carries_from_and_to() {
    let before = instance_with(&[("@alaydriem/zoom", "1.0.0", official())]);
    let after = instance_with(&[("@alaydriem/zoom", "1.1.0", official())]);

    let events = ended(&update(&["@alaydriem/zoom"]), Some(&before), Some(&after));

    assert_eq!(events.len(), 1);
    assert_eq!(events[0].name, "mods_updated");
    assert_eq!(prop(&events[0], "from_version"), &json!("1.0.0"));
    assert_eq!(prop(&events[0], "to_version"), &json!("1.1.0"));
    assert_eq!(prop(&events[0], "source"), &json!("official"));

    let events = ended(&update(&["@alaydriem/zoom"]), None, Some(&after));
    assert_eq!(prop(&events[0], "from_version"), &Value::Null);
    assert_eq!(prop(&events[0], "to_version"), &json!("1.1.0"));
}

#[test]
fn update_with_amml_row_gives_amml_updated() {
    let mut before = instance_with(&[("@alaydriem/zoom", "1.0.0", official())]);
    before.amml.version = Some("26.60.1".to_string());
    let mut after = instance_with(&[("@alaydriem/zoom", "1.1.0", official())]);
    after.amml.version = Some("26.60.2".to_string());

    let events = ended(&update(&["@alaydriem/zoom", AMML_ID]), Some(&before), Some(&after));

    let names: Vec<&str> = events.iter().map(|event| event.name.as_str()).collect();
    assert_eq!(names, vec!["mods_updated", "amml_updated"]);
    assert_eq!(prop(&events[1], "from_version"), &json!("26.60.1"));
    assert_eq!(prop(&events[1], "to_version"), &json!("26.60.2"));
}

#[test]
fn update_amml_job_carries_from_and_to() {
    let mut before = instance_with(&[]);
    before.amml.version = Some("26.60.1".to_string());
    let mut after = instance_with(&[]);
    after.amml.version = Some("26.60.2".to_string());

    let events = ended(&JobKind::UpdateAmml { name: "secret-instance".to_string() }, Some(&before), Some(&after));

    assert_eq!(events.len(), 1);
    assert_eq!(events[0].name, "amml_updated");
    assert_eq!(prop(&events[0], "from_version"), &json!("26.60.1"));
    assert_eq!(prop(&events[0], "to_version"), &json!("26.60.2"));
}

#[test]
fn install_url_is_unlisted_with_no_url() {
    let kind = JobKind::InstallUrl {
        name: "secret-instance".to_string(),
        url: "https://example.test/private.zip".to_string(),
        consent: true,
    };

    let events = ended(&kind, None, None);

    assert_eq!(events.len(), 1);
    assert_eq!(events[0].name, "mods_installed");
    assert_eq!(prop(&events[0], "mod_id"), &json!("unlisted"));
    assert_eq!(prop(&events[0], "source"), &json!("url"));
    assert_eq!(prop(&events[0], "flow"), &json!("url"));
    assert_eq!(prop(&events[0], "duration_ms"), &json!(2_500));
}

#[test]
fn create_done_reports_each_mod_with_new_instance_flow() {
    let after = instance_with(&[
        (AMML_ID, "26.60.1", official()),
        ("@alaydriem/zoom", "1.2.0", official()),
        ("@alaydriem/minimap", "0.4.1", official()),
    ]);

    let events = ended(&create(false, &["@alaydriem/zoom", "@alaydriem/minimap"]), None, Some(&after));

    let names: Vec<&str> = events.iter().map(|event| event.name.as_str()).collect();
    assert_eq!(names, vec!["instance_created", "mods_installed", "mods_installed"]);
    assert_eq!(prop(&events[1], "mod_id"), &json!("@alaydriem/zoom"));
    assert_eq!(prop(&events[1], "mod_version"), &json!("1.2.0"));
    assert_eq!(prop(&events[1], "source"), &json!("official"));
    assert_eq!(prop(&events[1], "duration_ms"), &json!(2_500));
    assert_eq!(prop(&events[2], "mod_id"), &json!("@alaydriem/minimap"));
    assert!(events[1..].iter().all(|event| prop(event, "flow") == &json!("new_instance")));
}

#[test]
fn failed_job_has_kind_not_code() {
    let fault = Samples::fault(FaultKindView::DownloadFailed, "C:\\Users\\someone\\x");
    let last = Samples::snapshot("create-instance", JobStateView::Failed, Vec::new(), Some(fault), 1_000);

    let events = UsageReporter::job_ended(&create(false, &[]), &last, None, None, 3_500);

    assert_eq!(events.len(), 1);
    assert_eq!(events[0].name, "job_failed");
    assert_eq!(prop(&events[0], "job"), &json!("create-instance"));
    assert_eq!(prop(&events[0], "fault_kind"), &json!("download-failed"));
    assert_eq!(prop(&events[0], "game_version"), &json!("1.26.60.5"));
    assert!(!events[0].properties.contains_key("code"));
}

#[test]
fn cancelled_job() {
    let last = Samples::snapshot("update-amml", JobStateView::Cancelled, Vec::new(), None, 1_000);

    let events = UsageReporter::job_ended(
        &JobKind::UpdateAmml { name: "secret-instance".to_string() },
        &last,
        None,
        None,
        3_500,
    );

    assert_eq!(events.len(), 1);
    assert_eq!(events[0].name, "job_cancelled");
    assert_eq!(prop(&events[0], "job"), &json!("update-amml"));
}

#[test]
fn setup_data_adopted() {
    let adopted = ended(&JobKind::SetupData { source: "C:\\Users\\someone\\worlds".to_string() }, None, None);
    let clean = ended(&JobKind::SetupData { source: "scratch".to_string() }, None, None);

    assert_eq!(adopted[0].name, "first_run_completed");
    assert_eq!(prop(&adopted[0], "adopted"), &json!(true));
    assert_eq!(prop(&clean[0], "adopted"), &json!(false));
}

#[test]
fn other_jobs_give_no_event() {
    assert!(ended(&JobKind::InstallGameInput, None, None).is_empty());
    assert!(ended(&JobKind::CopyWorlds { source: "x".to_string() }, None, None).is_empty());
}

#[test]
fn launch_failed_game_exited() {
    let event = UsageReporter::launch_failed(&BridgeError::GameExited(Some(3)));

    assert_eq!(event.name, "launch_failed");
    assert_eq!(prop(&event, "exit_code"), &json!(3));
    assert!(event.properties.contains_key("fault_kind"));

    let other = UsageReporter::launch_failed(&BridgeError::Gdk(GdkError::Cancelled));
    assert!(other.properties.contains_key("fault_kind"));
    assert!(!other.properties.contains_key("exit_code"));
}

#[test]
fn launched_counts_mods() {
    let mut state =
        instance_with(&[("@alaydriem/zoom", "1.0.0", official()), ("@alaydriem/minimap", "1.0.0", official())]);
    state.mods[1].enabled = false;

    let event = UsageReporter::launched(&state);

    assert_eq!(event.name, "game_launched");
    assert_eq!(prop(&event, "game_version"), &json!("1.26.60.5"));
    assert_eq!(prop(&event, "preview"), &json!(false));
    assert_eq!(prop(&event, "amml_version"), &json!("26.60.1"));
    assert_eq!(prop(&event, "mod_count"), &json!(2));
    assert_eq!(prop(&event, "enabled_mod_count"), &json!(1));
}

#[test]
fn mod_events_hide_unlisted_ids() {
    let url = ModSource::Url("https://example.test/private.zip".to_string());

    let removed = UsageReporter::mod_removed("@alaydriem/zoom", Some(&official()));
    let toggled = UsageReporter::mod_toggled("@secret/linked", Some(&url), false);
    let unknown = UsageReporter::mod_removed("@secret/gone", None);

    assert_eq!(removed.name, "mod_removed");
    assert_eq!(prop(&removed, "mod_id"), &json!("@alaydriem/zoom"));
    assert_eq!(prop(&removed, "source"), &json!("official"));
    assert_eq!(toggled.name, "mod_toggled");
    assert_eq!(prop(&toggled, "mod_id"), &json!("unlisted"));
    assert_eq!(prop(&toggled, "source"), &json!("url"));
    assert_eq!(prop(&toggled, "enabled"), &json!(false));
    assert_eq!(prop(&unknown, "mod_id"), &json!("unlisted"));
    assert_eq!(prop(&unknown, "source"), &json!("local"));
}

#[test]
fn registry_official_flag() {
    let added = UsageReporter::registry_added(OFFICIAL);
    let removed = UsageReporter::registry_removed("https://other.test/registry/");

    assert_eq!(added.name, "registry_added");
    assert_eq!(prop(&added, "official"), &json!(true));
    assert_eq!(removed.name, "registry_removed");
    assert_eq!(prop(&removed, "official"), &json!(false));
    assert!(!added.properties.contains_key("url"));
    assert!(!removed.properties.contains_key("url"));
}

#[test]
fn version_removed_names_the_version() {
    let event = UsageReporter::version_removed("1.26.60.05");

    assert_eq!(event.name, "game_version_removed");
    assert_eq!(prop(&event, "game_version"), &json!("1.26.60.5"));
}

#[test]
fn game_version_has_one_spelling_in_every_event() {
    let kind = create(false, &[]);
    let done = Samples::snapshot("create-instance", JobStateView::Done, Vec::new(), None, 1_000);
    let fault = Samples::fault(FaultKindView::DownloadFailed, "x");
    let failed = Samples::snapshot("create-instance", JobStateView::Failed, Vec::new(), Some(fault), 1_000);
    let events = [
        UsageReporter::job_ended(&kind, &done, None, None, 2_000).remove(0),
        UsageReporter::job_ended(&kind, &failed, None, None, 2_000).remove(0),
        UsageReporter::launched(&Samples::instance(root(), "secret-instance")),
        UsageReporter::version_removed("1.26.60.05"),
    ];

    let spellings: Vec<&Value> = events.iter().map(|event| prop(event, "game_version")).collect();

    assert!(spellings.iter().all(|spelling| *spelling == spellings[0]), "{spellings:?}");
}

#[test]
fn page_viewed_rules() {
    let page = UsageReporter::page_viewed("/instances/[name]", "en-US").unwrap();
    assert_eq!(page.name, "page_viewed");
    assert_eq!(prop(&page, "route"), &json!("/instances/[name]"));
    assert_eq!(prop(&page, "locale"), &json!("en-US"));

    assert!(UsageReporter::page_viewed("instances", "en-US").is_none());
    assert!(UsageReporter::page_viewed(&format!("/{}", "a".repeat(100)), "en-US").is_none());
    assert!(UsageReporter::page_viewed(&format!("/{}", "a".repeat(99)), "en-US").is_some());

    let long = UsageReporter::page_viewed("/", &"x".repeat(60)).unwrap();
    assert_eq!(prop(&long, "locale"), &json!("x".repeat(35)));
}

#[test]
fn no_private_text_in_any_event() {
    let url = "https://example.test/private.zip";
    let code = "C:\\Users\\someone\\x";
    let linked = ModSource::Url(url.to_string());
    let before = instance_with(&[("@secret/linked", "1.0.0", linked.clone())]);
    let after = instance_with(&[("@secret/linked", "1.1.0", linked.clone())]);
    let failed = |kind: &JobKind| {
        let fault = Samples::fault(FaultKindView::OperationFailed, code);
        let last = Samples::snapshot(kind.slug(), JobStateView::Failed, Vec::new(), Some(fault), 1_000);
        UsageReporter::job_ended(kind, &last, Some(&before), Some(&after), 3_500)
    };
    let kinds = [
        create(false, &["@secret/linked"]),
        install(&["@secret/linked"]),
        update(&["@secret/linked", AMML_ID]),
        JobKind::InstallUrl { name: "secret-instance".to_string(), url: url.to_string(), consent: true },
        JobKind::UpdateAmml { name: "secret-instance".to_string() },
        JobKind::SetupData { source: "scratch".to_string() },
    ];
    let mut events: Vec<UsageEvent> = Vec::new();
    for kind in &kinds {
        events.extend(ended(kind, Some(&before), Some(&after)));
        events.extend(failed(kind));
    }
    events.push(UsageReporter::launched(&after));
    events.push(UsageReporter::launch_failed(&BridgeError::Refused(code.to_string())));
    events.push(UsageReporter::launch_failed(&BridgeError::GameExited(Some(1))));
    events.push(UsageReporter::mod_removed("@secret/linked", Some(&linked)));
    events.push(UsageReporter::mod_toggled("@secret/linked", Some(&linked), true));
    events.push(UsageReporter::registry_added(url));
    events.push(UsageReporter::registry_removed(url));
    events.push(UsageReporter::version_removed("1.26.60.05"));
    events.extend(UsageReporter::page_viewed("/instances/[name]", "en-US"));

    let text = serde_json::to_string(&events.iter().map(|e| (&e.name, &e.properties)).collect::<Vec<_>>()).unwrap();

    assert!(events.len() > 20);
    for private in ["secret-instance", url, code, "C:\\\\Users", "@secret/linked"] {
        assert!(!text.contains(private), "{private} is in {text}");
    }
}
