use crate::support::RecordingPoster;
use amml_gdk::AmmlPaths;
use amml_launcher_analytics::AnalyticsService;
use amml_launcher_app_lib::app::{AnalyticsSetup, AppUsage};
use amml_launcher_bridge::{BridgeError, InstallKind, JobKind};
use amml_launcher_core::{LauncherPaths, ModSource};
use std::path::Path;
use std::sync::Arc;

fn usage(root: &Path) -> (AppUsage, Arc<RecordingPoster>, Arc<AnalyticsService>) {
    let poster = Arc::new(RecordingPoster::new());
    let analytics = AnalyticsSetup::open_with(
        root,
        &InstallKind::Standalone,
        Some("phc_key"),
        Some("https://eu.i.posthog.com"),
        poster.clone(),
    );
    let paths = LauncherPaths::new(AmmlPaths::new(root.to_path_buf()));
    (AppUsage::new(Arc::clone(&analytics), paths), poster, analytics)
}

fn instance(root: &Path, name: &str) {
    let dir = root.join("instances").join(name);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("Minecraft.Windows.exe.bak"), b"exe").unwrap();
    std::fs::write(
        dir.join("version.json"),
        format!(
            "{{\"name\":\"{name}\",\"gameVersion\":\"1.26.60.05\",\"type\":\"release\",\"enableIsolation\":true,\"launchArgs\":\"\",\"envVars\":\"\"}}"
        ),
    )
    .unwrap();
    let mod_dir = dir.join("mods").join("amml").join("@me").join("mine");
    std::fs::create_dir_all(&mod_dir).unwrap();
    std::fs::write(
        mod_dir.join("amml.hcl"),
        "namespace = \"me\"\nname = \"mine\"\nentry = \"mine.dll\"\napi_version = 2\n",
    )
    .unwrap();
}

#[test]
fn an_instance_and_the_source_of_its_mod_are_read_from_disk() {
    let root = tempfile::tempdir().unwrap();
    instance(root.path(), "one");
    let (usage, _, _) = usage(root.path());

    assert_eq!(usage.instance("one").unwrap().name, "one");
    assert_eq!(usage.mod_source("one", "@me/mine"), Some(ModSource::Local));
    assert_eq!(usage.mod_source("one", "@me/other"), None);
}

#[test]
fn a_missing_or_unsafe_instance_name_reads_as_none() {
    let root = tempfile::tempdir().unwrap();
    instance(root.path(), "one");
    let (usage, _, _) = usage(root.path());

    assert!(usage.instance("missing").is_none());
    assert!(usage.instance("..\\one").is_none());
    assert!(usage.mod_source("missing", "@me/mine").is_none());
}

#[test]
fn a_job_reads_the_instance_it_names_and_an_app_wide_job_reads_none() {
    let root = tempfile::tempdir().unwrap();
    instance(root.path(), "one");
    let (usage, _, _) = usage(root.path());

    let update = JobKind::UpdateAmml { name: "one".to_string() };
    assert_eq!(usage.job_instance(&update).unwrap().name, "one");
    let create = JobKind::CreateInstance {
        name: "one".to_string(),
        game: "1.26.60.05".to_string(),
        preview: false,
        own_data: false,
        mods: Vec::new(),
        copy_from: None,
    };
    assert_eq!(usage.job_instance(&create).unwrap().name, "one");
    assert!(usage.job_instance(&JobKind::InstallGameInput).is_none());
}

#[test]
fn a_launch_event_follows_the_result_and_names_no_instance() {
    let root = tempfile::tempdir().unwrap();
    instance(root.path(), "secret-name");
    let (usage, poster, analytics) = usage(root.path());
    let state = usage.instance("secret-name");

    usage.launch_done(state.as_ref(), &Ok(()));
    usage.launch_done(state.as_ref(), &Err(BridgeError::Busy));
    analytics.flush();

    let body = poster.posts()[0].1.clone();
    assert!(body.contains("\"event\":\"game_launched\""));
    assert!(body.contains("\"event\":\"launch_failed\""));
    assert!(!body.contains("secret-name"));
}

#[test]
fn only_a_successful_change_is_reported() {
    let root = tempfile::tempdir().unwrap();
    let (usage, _, analytics) = usage(root.path());

    usage.mod_removed("@me/mine", None, &Err(BridgeError::Busy));
    usage.mod_toggled("@me/mine", None, true, &Err(BridgeError::Busy));
    usage.registry_added("https://example.test/", &Err(BridgeError::Busy));
    usage.registry_removed("https://example.test/", &Err(BridgeError::Busy));
    usage.version_removed("1.26.60.05", &Ok(false));
    assert_eq!(analytics.queued(), 0);

    usage.mod_removed("@me/mine", None, &Ok(()));
    usage.version_removed("1.26.60.05", &Ok(true));
    assert_eq!(analytics.queued(), 2);
}

#[test]
fn a_page_that_is_no_route_is_not_reported() {
    let root = tempfile::tempdir().unwrap();
    let (usage, _, analytics) = usage(root.path());

    usage.page_viewed("typed text", "en");
    assert_eq!(analytics.queued(), 0);
    usage.page_viewed("/instances/[name]", "en");
    assert_eq!(analytics.queued(), 1);
}
