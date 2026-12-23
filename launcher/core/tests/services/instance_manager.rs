use crate::support::{Catalogues, FakeServer, Harness, InstanceFolder, RegistryTree, Route};
use amml_gdk::GameVersion;
use amml_launcher_core::{
    AmmlLevel, AmmlUpdate, CoreProgress, DataChoice, HclText, InstanceReader, LauncherBlockStore, LauncherError,
    LauncherModEntry, ModChange, ModId, ModSource, NewInstanceRequest, NotCopiedReason, UrlInspector,
};
use std::collections::BTreeSet;

fn game() -> GameVersion {
    GameVersion::parse("1.26.60.5").unwrap()
}

fn request(harness: &Harness, name: &str) -> NewInstanceRequest {
    NewInstanceRequest {
        game: game(),
        preview: false,
        name: name.to_string(),
        amml: None,
        amml_zip: None,
        mods: None,
        data: DataChoice::Shared(harness.paths.default_data_dir()),
        copy_from: None,
    }
}

fn standard(harness: &Harness) {
    let amml = harness.amml_release("26.60.1", 2, &["1.26.60.5"]);
    let docs = [
        harness.mod_document("amml", "modmanager", true, false, "26.60.1", 2),
        harness.mod_document("alaydriem", "zoom", false, true, "26.60.1", 2),
        harness.mod_document("alaydriem", "peek", false, false, "26.60.1", 2),
    ];
    harness.publish(vec![amml], &docs);
}

// the core mod and two default mods
fn with_two_defaults(harness: &Harness) {
    let amml = harness.amml_release("26.60.1", 2, &["1.26.60.5"]);
    let docs = [
        harness.mod_document("amml", "modmanager", true, false, "26.60.1", 2),
        harness.mod_document("alaydriem", "zoom", false, true, "26.60.1", 2),
        harness.mod_document("alaydriem", "peek", false, true, "26.60.1", 2),
    ];
    harness.publish(vec![amml], &docs);
}

fn existing_instance(harness: &Harness, name: &str, amml_version: &str) -> std::path::PathBuf {
    let dir = harness.paths.instance(name);
    std::fs::create_dir_all(&dir).unwrap();
    InstanceFolder::create(&dir, "1.26.60.05").with_amml(Some(amml_version));
    dir
}

#[test]
fn a_new_instance_gets_amml_core_and_default_mods() {
    let harness = Harness::new();
    standard(&harness);
    let mut steps = Vec::new();
    let outcome = harness.manager().create(&request(&harness, "test-1"), &mut |step| steps.push(step)).unwrap();

    assert!(outcome.version_installed);
    assert!(outcome.skipped_mods.is_empty());
    assert_eq!(harness.installer.calls(), 1);
    let state = &outcome.state;
    assert_eq!(state.amml.version.as_deref(), Some("26.60.1"));
    assert!(state.managed);
    let ids: Vec<String> = state.mods.iter().map(|installed| installed.id.as_str()).collect();
    assert_eq!(ids, vec!["@alaydriem/zoom", "@amml/modmanager"]);
    let official = ModSource::Registry(harness.server.base());
    assert!(state.mods.iter().all(|installed| installed.enabled && installed.source == official));

    let block = LauncherBlockStore::read(&state.folder).unwrap();
    assert_eq!(block.amml.as_deref(), Some("26.60.1"));
    assert_eq!(block.mods["@amml/modmanager"].source, official);
    assert_eq!(block.mods["@alaydriem/zoom"].version.as_deref(), Some("26.60.1"));
    assert_eq!(state.data_dir, Some(harness.paths.default_data_dir()));
    let version_json = std::fs::read_to_string(state.folder.join("version.json")).unwrap();
    assert!(version_json.contains("\"enableIsolation\": false"), "{version_json}");
    assert!(state.folder.join("Minecraft.Windows.exe.bak").is_file());
    assert!(harness.downloads_empty());
    assert!(steps.contains(&CoreProgress::CreatingInstance) && steps.contains(&CoreProgress::Done));
    assert!(steps.iter().any(|step| matches!(step, CoreProgress::InstallingMod { id } if id == "@amml/modmanager")));
}

fn picked_instance(harness: &Harness, mods: Option<Vec<String>>) -> (Vec<String>, Vec<CoreProgress>) {
    let mut asked = request(harness, "test-1");
    asked.mods = mods;
    let mut steps = Vec::new();
    let outcome = harness.manager().create(&asked, &mut |step| steps.push(step)).unwrap();
    let ids = outcome.state.mods.iter().map(|installed| installed.id.as_str()).collect();
    (ids, steps)
}

#[test]
fn a_new_instance_installs_only_the_picked_default_mods() {
    let harness = Harness::new();
    with_two_defaults(&harness);
    let (ids, _) = picked_instance(&harness, Some(vec!["@alaydriem/peek".into()]));
    assert_eq!(ids, vec!["@alaydriem/peek", "@amml/modmanager"]);
}

#[test]
fn a_new_instance_with_no_picked_mods_still_gets_the_core_mods() {
    let harness = Harness::new();
    with_two_defaults(&harness);
    let (ids, _) = picked_instance(&harness, Some(vec![]));
    assert_eq!(ids, vec!["@amml/modmanager"]);
}

#[test]
fn a_picked_core_or_unknown_id_installs_nothing_extra() {
    let harness = Harness::new();
    with_two_defaults(&harness);
    let (ids, steps) = picked_instance(&harness, Some(vec!["@amml/modmanager".into(), "@alaydriem/other".into()]));
    assert_eq!(ids, vec!["@amml/modmanager"]);
    let installing = steps
        .iter()
        .filter(|step| matches!(step, CoreProgress::InstallingMod { id } if id == "@amml/modmanager"))
        .count();
    assert_eq!(installing, 1);
}

#[test]
fn new_instance_mods_lists_core_and_default_mods_for_the_game() {
    let harness = Harness::new();
    with_two_defaults(&harness);
    let listed = harness.manager().new_instance_mods(&game()).unwrap();
    let ids: BTreeSet<String> = listed.mods.iter().map(|resolved| resolved.document.id.clone()).collect();
    let expected: BTreeSet<String> =
        ["@amml/modmanager", "@alaydriem/zoom", "@alaydriem/peek"].into_iter().map(String::from).collect();
    assert_eq!(ids, expected);
    let core: Vec<&str> =
        listed.mods.iter().filter(|resolved| resolved.core).map(|resolved| resolved.document.id.as_str()).collect();
    assert_eq!(core, vec!["@amml/modmanager"]);
    assert!(listed.blocked.is_empty());
}

#[test]
fn new_instance_mods_lists_a_default_that_needs_a_newer_amml_as_blocked() {
    let harness = Harness::new();
    let amml = harness.amml_release("26.60.1", 2, &["1.26.60.5"]);
    let docs = [
        harness.mod_document("amml", "modmanager", true, false, "26.60.1", 2),
        RegistryTree::document(
            "alaydriem",
            "gated",
            false,
            true,
            vec![RegistryTree::release_min("1.0.0", 2, Some("26.62.0"))],
        ),
    ];
    harness.publish(vec![amml], &docs);
    let listed = harness.manager().new_instance_mods(&game()).unwrap();
    let ids: Vec<&str> = listed.mods.iter().map(|resolved| resolved.document.id.as_str()).collect();
    assert_eq!(ids, vec!["@amml/modmanager"]);
    assert_eq!(listed.blocked.len(), 1);
    assert_eq!(listed.blocked[0].document.id, "@alaydriem/gated");
    assert_eq!(listed.blocked[0].needs.version, "26.62.0");
}

#[test]
fn new_instance_mods_refuses_a_game_no_release_lists() {
    let harness = Harness::new();
    with_two_defaults(&harness);
    let unlisted = GameVersion::parse("1.26.70.1").unwrap();
    let result = harness.manager().new_instance_mods(&unlisted);
    assert!(matches!(result, Err(LauncherError::NotSupported { game }) if game == "1.26.70.1"));
}

#[test]
fn an_unsupported_game_is_refused_before_any_change() {
    let harness = Harness::new();
    standard(&harness);
    let mut asked = request(&harness, "test-1");
    asked.game = GameVersion::parse("1.26.70.1").unwrap();
    let result = harness.manager().create(&asked, &mut |_| {});
    assert!(matches!(result, Err(LauncherError::NotSupported { game }) if game == "1.26.70.1"));
    assert_eq!(harness.installer.calls(), 0);
    assert!(!harness.paths.gdk().instances().exists());
    assert!(!harness.paths.gdk().versions().exists());

    let mut pinned = request(&harness, "test-1");
    pinned.amml = Some("26.59.0".to_string());
    assert!(matches!(harness.manager().create(&pinned, &mut |_| {}), Err(LauncherError::NotSupported { .. })));
    assert_eq!(harness.installer.calls(), 0);
}

#[test]
fn an_installed_version_is_not_installed_again() {
    let harness = Harness::new();
    standard(&harness);
    InstanceFolder::game_files(&harness.paths.gdk().versions().join("1.26.60.05"));
    let outcome = harness.manager().create(&request(&harness, "test-1"), &mut |_| {}).unwrap();
    assert!(!outcome.version_installed);
    assert_eq!(harness.installer.calls(), 0);
}

#[test]
fn a_taken_or_bad_name_is_refused_before_any_download() {
    let harness = Harness::new();
    standard(&harness);
    existing_instance(&harness, "taken", "26.60.0");
    assert!(matches!(harness.manager().create(&request(&harness, "taken"), &mut |_| {}), Err(LauncherError::Gdk(_))));
    assert!(matches!(
        harness.manager().create(&request(&harness, "bad name"), &mut |_| {}),
        Err(LauncherError::Gdk(_))
    ));
    assert_eq!(harness.installer.calls(), 0);
}

#[test]
fn a_core_mod_failure_removes_the_instance_but_keeps_the_version() {
    let harness = Harness::new();
    standard(&harness);
    harness.corrupt_zip("amml-modmanager-26.60.1.zip");
    let result = harness.manager().create(&request(&harness, "test-1"), &mut |_| {});
    assert!(matches!(result, Err(LauncherError::ChecksumMismatch { .. })), "{result:?}");
    assert!(!harness.paths.instance("test-1").exists());
    assert!(harness.paths.gdk().versions().join("1.26.60.05").is_dir());
    assert!(harness.downloads_empty());
}

#[test]
fn an_amml_failure_removes_the_instance() {
    let harness = Harness::new();
    standard(&harness);
    harness.corrupt_zip("amml-26.60.1.zip");
    let result = harness.manager().create(&request(&harness, "test-1"), &mut |_| {});
    assert!(matches!(result, Err(LauncherError::ChecksumMismatch { .. })), "{result:?}");
    assert!(!harness.paths.instance("test-1").exists());
}

#[test]
fn a_default_mod_failure_is_reported_and_the_instance_kept() {
    let harness = Harness::new();
    standard(&harness);
    harness.corrupt_zip("alaydriem-zoom-26.60.1.zip");
    let outcome = harness.manager().create(&request(&harness, "test-1"), &mut |_| {}).unwrap();
    assert_eq!(outcome.skipped_mods.len(), 1);
    assert_eq!(outcome.skipped_mods[0].0, "@alaydriem/zoom");
    assert!(outcome.skipped_mods[0].1.contains("checksum"), "{:?}", outcome.skipped_mods);
    let ids: Vec<String> = outcome.state.mods.iter().map(|installed| installed.id.as_str()).collect();
    assert_eq!(ids, vec!["@amml/modmanager"]);
    assert!(harness.paths.instance("test-1").is_dir());
    assert!(harness.downloads_empty());
}

#[test]
fn delete_needs_the_exact_name_and_never_touches_shared_data() {
    let harness = Harness::new();
    let dir = existing_instance(&harness, "one", "26.60.1");
    let shared = harness.paths.default_data_dir().join("Minecraft Bedrock");
    std::fs::create_dir_all(&shared).unwrap();
    std::fs::write(shared.join("x"), b"world").unwrap();
    // the instance points at the shared folder
    std::fs::write(
        dir.join("amml").join("instance.hcl"),
        format!("data_dir = {}\n", HclText::quote(&harness.paths.default_data_dir().to_string_lossy())),
    )
    .unwrap();
    let manager = harness.manager();

    assert!(matches!(manager.delete("one", "two"), Err(LauncherError::ConfirmMismatch { .. })));
    assert!(matches!(manager.delete("one", ""), Err(LauncherError::ConfirmMismatch { .. })));
    assert!(dir.is_dir());

    manager.delete("one", "one").unwrap();
    assert!(!dir.exists());
    assert_eq!(std::fs::read(shared.join("x")).unwrap(), b"world");

    for bad in ["..\\x", "../x", ".staging-1", ".hidden", "", "a\\b"] {
        assert!(matches!(manager.delete(bad, bad), Err(LauncherError::Gdk(_))), "{bad}");
    }
    assert!(harness.paths.default_data_dir().is_dir());
}

#[test]
fn delete_of_a_running_instance_is_refused() {
    let harness = Harness::new();
    let dir = existing_instance(&harness, "one", "26.60.1");
    harness.processes.start(5, dir.join("Minecraft.Windows.exe"));
    let before = InstanceFolder::hashes(&dir);
    assert!(matches!(harness.manager().delete("one", "one"), Err(LauncherError::InstanceRunning(_))));
    assert_eq!(InstanceFolder::hashes(&dir), before);
    assert!(matches!(harness.manager().delete("missing", "missing"), Err(LauncherError::NotAnInstance(_))));
}

#[test]
fn update_amml_replaces_the_loader_and_records_the_version() {
    let harness = Harness::new();
    let amml_old = harness.amml_release("26.60.0", 2, &["1.26.60.5"]);
    let amml_new = harness.amml_release("26.60.1", 2, &["1.26.60.5"]);
    harness.publish(vec![amml_new, amml_old], &[]);
    let dir = existing_instance(&harness, "one", "26.60.0");
    LauncherBlockStore::set_amml(&dir, "26.60.0").unwrap();

    let version = harness.manager().update_amml("one", None, &mut |_| {}).unwrap();
    assert_eq!(version, AmmlUpdate::Installed("26.60.1".to_string()));
    assert_eq!(std::fs::read(dir.join("amml.dll")).unwrap(), b"loader 26.60.1");
    assert_eq!(LauncherBlockStore::read(&dir).unwrap().amml.as_deref(), Some("26.60.1"));
    assert_eq!(InstanceReader::read(&dir).unwrap().amml.version.as_deref(), Some("26.60.1"));
    assert!(harness.downloads_empty());

    let back = harness.manager().update_amml("one", Some("26.60.0".to_string()), &mut |_| {}).unwrap();
    assert_eq!(back, AmmlUpdate::Installed("26.60.0".to_string()));
    assert_eq!(std::fs::read(dir.join("amml.dll")).unwrap(), b"loader 26.60.0");
}

// public AMML 26.71.1; the instance holds `installed`, which the registry does not list
fn newer_than_public(harness: &Harness, installed: &str) -> std::path::PathBuf {
    harness.publish(vec![harness.amml_release("26.71.1", 2, &["1.26.60.5"])], &[]);
    let dir = existing_instance(harness, "one", installed);
    LauncherBlockStore::set_amml(&dir, installed).unwrap();
    dir
}

#[test]
fn update_amml_without_a_version_keeps_a_newer_installed_amml() {
    let harness = Harness::new();
    let dir = newer_than_public(&harness, "26.71.3");
    let before = InstanceFolder::hashes(&dir);
    let names = InstanceFolder::names(&dir);

    let version = harness.manager().update_amml("one", None, &mut |_| {}).unwrap();

    assert_eq!(version, AmmlUpdate::KeptNewer { installed: "26.71.3".to_string(), listed: "26.71.1".to_string() });
    assert_eq!(harness.server.count("/zips/amml-26.71.1.zip"), 0);
    assert_eq!(InstanceFolder::hashes(&dir), before);
    assert_eq!(InstanceFolder::names(&dir), names);
}

#[test]
fn update_amml_to_a_named_version_replaces_a_newer_installed_amml() {
    let harness = Harness::new();
    let dir = newer_than_public(&harness, "26.71.3");

    let version = harness.manager().update_amml("one", Some("26.71.1".to_string()), &mut |_| {}).unwrap();

    assert_eq!(version, AmmlUpdate::Installed("26.71.1".to_string()));
    assert_eq!(std::fs::read(dir.join("amml.dll")).unwrap(), b"loader 26.71.1");
    assert_eq!(LauncherBlockStore::read(&dir).unwrap().amml.as_deref(), Some("26.71.1"));
}

#[test]
fn update_amml_of_a_local_build_does_not_count_as_a_newer_installed_amml() {
    let harness = Harness::new();
    let dir = newer_than_public(&harness, "26.71.3+local");

    let version = harness.manager().update_amml("one", None, &mut |_| {}).unwrap();

    assert_eq!(version, AmmlUpdate::Installed("26.71.1".to_string()));
    assert_eq!(std::fs::read(dir.join("amml.dll")).unwrap(), b"loader 26.71.1");
}

// AMML 26.60.0 with the old manager from the official registry, which now has 26.60.1 of both
fn old_manager_instance(harness: &Harness) -> std::path::PathBuf {
    let amml = harness.amml_release("26.60.1", 2, &["1.26.60.5"]);
    let docs = [harness.mod_document("amml", "modmanager", true, false, "26.60.1", 2)];
    harness.publish(vec![amml], &docs);
    let dir = existing_instance(harness, "one", "26.60.0");
    InstanceFolder { dir: dir.clone() }.with_mod(true, "amml", "modmanager", Some("26.60.0"), 2);
    LauncherBlockStore::set_amml(&dir, "26.60.0").unwrap();
    held_from(&dir, "@amml/modmanager", Some("26.60.0"), ModSource::Registry(harness.server.base()));
    dir
}

fn held_from(dir: &std::path::Path, id: &str, version: Option<&str>, source: ModSource) {
    let entry = LauncherModEntry { version: version.map(String::from), source, core: Some(true) };
    LauncherBlockStore::set_mod(dir, id, entry).unwrap();
}

#[test]
fn update_amml_updates_the_mod_manager_too() {
    let harness = Harness::new();
    let dir = old_manager_instance(&harness);

    let mut steps = Vec::new();
    harness.manager().update_amml("one", None, &mut |step| steps.push(step)).unwrap();

    let folder = InstanceFolder { dir: dir.clone() }.mod_folder(true, "amml", "modmanager");
    assert_eq!(std::fs::read(dir.join("amml.dll")).unwrap(), b"loader 26.60.1");
    assert_eq!(std::fs::read(folder.join("modmanager.dll")).unwrap(), b"dll 26.60.1");
    assert_eq!(std::fs::read(folder.join("config").join("keys.hcl")).unwrap(), b"old keys");
    let block = LauncherBlockStore::read(&dir).unwrap();
    assert_eq!(block.amml.as_deref(), Some("26.60.1"));
    assert_eq!(block.mods["@amml/modmanager"].version.as_deref(), Some("26.60.1"));
    assert!(InstanceFolder::names(&dir).iter().all(|name| !name.contains(".old-")));
    assert!(steps.iter().any(|step| matches!(step, CoreProgress::InstallingMod { id } if id == "@amml/modmanager")));
    assert_eq!(steps.last(), Some(&CoreProgress::Done));
    assert!(harness.downloads_empty());
}

#[test]
fn a_failed_manager_download_puts_the_old_amml_back() {
    let harness = Harness::new();
    let dir = old_manager_instance(&harness);
    harness.server.replace("/zips/amml-modmanager-26.60.1.zip", failing(500));
    let before = InstanceFolder::hashes(&dir);
    let mut names = InstanceFolder::names(&dir);

    let result = harness.manager().update_amml("one", None, &mut |_| {});

    assert!(matches!(result, Err(LauncherError::Gdk(_))), "{result:?}");
    assert_eq!(InstanceFolder::hashes(&dir), before);
    let mut after = InstanceFolder::names(&dir);
    names.sort();
    after.sort();
    assert_eq!(after, names);
    assert_eq!(LauncherBlockStore::read(&dir).unwrap().amml.as_deref(), Some("26.60.0"));
}

#[test]
fn update_amml_updates_both_when_the_new_manager_needs_the_new_amml() {
    let harness = Harness::new();
    let dir = old_manager_instance(&harness);
    let amml = harness.amml_release("26.60.1", 2, &["1.26.60.5"]);
    let mut manager = harness.mod_document("amml", "modmanager", true, false, "26.60.1", 2);
    manager.versions[0].min_amml = Some("26.60.1".to_string());
    harness.publish(vec![amml], &[manager]);

    harness.manager().update_amml("one", None, &mut |_| {}).unwrap();

    let folder = InstanceFolder { dir: dir.clone() }.mod_folder(true, "amml", "modmanager");
    assert_eq!(std::fs::read(dir.join("amml.dll")).unwrap(), b"loader 26.60.1");
    assert_eq!(std::fs::read(folder.join("modmanager.dll")).unwrap(), b"dll 26.60.1");
    let block = LauncherBlockStore::read(&dir).unwrap();
    assert_eq!(block.amml.as_deref(), Some("26.60.1"));
    assert_eq!(block.mods["@amml/modmanager"].version.as_deref(), Some("26.60.1"));
}

#[test]
fn a_locked_manager_file_puts_the_old_amml_back() {
    use std::os::windows::fs::OpenOptionsExt;

    let harness = Harness::new();
    let dir = old_manager_instance(&harness);
    let folder = InstanceFolder { dir: dir.clone() }.mod_folder(true, "amml", "modmanager");
    let before = InstanceFolder::hashes(&dir);
    let mut names = InstanceFolder::names(&dir);
    let held = std::fs::OpenOptions::new().read(true).share_mode(0).open(folder.join("modmanager.dll")).unwrap();

    let mut steps = Vec::new();
    let result = harness.manager().update_amml("one", None, &mut |step| steps.push(step));
    drop(held);

    assert!(result.is_err(), "{result:?}");
    // the new AMML was already in place when the manager failed
    assert!(steps.iter().any(|step| matches!(step, CoreProgress::InstallingAmml { .. })));
    assert!(steps.iter().any(|step| matches!(step, CoreProgress::InstallingMod { id } if id == "@amml/modmanager")));
    assert_eq!(InstanceFolder::hashes(&dir), before);
    let mut after = InstanceFolder::names(&dir);
    names.sort();
    after.sort();
    assert_eq!(after, names);
    assert_eq!(LauncherBlockStore::read(&dir).unwrap().amml.as_deref(), Some("26.60.0"));
}

#[test]
fn update_amml_leaves_other_core_mods_alone() {
    let harness = Harness::new();
    let amml = harness.amml_release("26.60.1", 2, &["1.26.60.5"]);
    let docs =
        ["fromurl", "unversioned", "newest"].map(|name| harness.mod_document("amml", name, true, false, "26.60.1", 2));
    harness.publish(vec![amml], &docs);
    let dir = existing_instance(&harness, "one", "26.60.0");
    InstanceFolder { dir: dir.clone() }
        .with_mod(true, "amml", "fromurl", Some("26.60.0"), 2)
        .with_mod(true, "amml", "unversioned", None, 2)
        .with_mod(true, "amml", "newest", Some("26.60.1"), 2);
    let official = ModSource::Registry(harness.server.base());
    let url = ModSource::Url("https://example.test/fromurl.zip".to_string());
    held_from(&dir, "@amml/fromurl", Some("26.60.0"), url);
    held_from(&dir, "@amml/unversioned", None, official.clone());
    held_from(&dir, "@amml/newest", Some("26.60.1"), official);
    let mods = InstanceFolder::hashes(&dir.join("mods"));

    harness.manager().update_amml("one", None, &mut |_| {}).unwrap();

    assert_eq!(std::fs::read(dir.join("amml.dll")).unwrap(), b"loader 26.60.1");
    assert_eq!(InstanceFolder::hashes(&dir.join("mods")), mods);
    for name in ["fromurl", "unversioned", "newest"] {
        assert_eq!(harness.server.count(&format!("/zips/amml-{name}-26.60.1.zip")), 0, "{name}");
    }
}

#[test]
fn update_amml_of_a_running_instance_changes_nothing() {
    let harness = Harness::new();
    harness.publish(vec![harness.amml_release("26.60.1", 2, &["1.26.60.5"])], &[]);
    let dir = existing_instance(&harness, "one", "26.60.0");
    harness.processes.start(5, dir.join("Minecraft.Windows.exe"));
    let before = InstanceFolder::hashes(&dir);
    assert!(matches!(harness.manager().update_amml("one", None, &mut |_| {}), Err(LauncherError::InstanceRunning(_))));
    assert_eq!(InstanceFolder::hashes(&dir), before);
}

#[test]
fn a_registry_mod_installs_and_an_inspected_zip_needs_consent() {
    let harness = Harness::new();
    standard(&harness);
    let dir = existing_instance(&harness, "one", "26.60.1");
    let mut manager = harness.manager();

    let id = ModId::parse("@alaydriem/peek").unwrap();
    let resolved = manager.catalogue_mut().resolve(&id, 2, &AmmlLevel::Local).unwrap();
    assert_eq!(manager.install_mod("one", &resolved, &mut |_| {}).unwrap(), ModChange::Installed);
    assert_eq!(
        manager.install_mod("one", &resolved, &mut |_| {}).unwrap(),
        ModChange::Updated { from: Some("26.60.1".to_string()) }
    );
    assert!(dir.join("mods").join("amml").join("@alaydriem").join("peek").join("amml.hcl").is_file());

    let url = harness.server.url("/zips/alaydriem-zoom-26.60.1.zip");
    let inspection = UrlInspector::inspect(manager.catalogue_mut(), &url, &mut |_| {}).unwrap();
    assert!(inspection.matched.is_some());
    assert_eq!(manager.install_inspected("one", inspection, false).unwrap(), ModChange::Installed);

    let mut third = harness.manager();
    let unlisted = third_zip(&harness);
    let inspection = UrlInspector::inspect(third.catalogue_mut(), &unlisted, &mut |_| {}).unwrap();
    assert!(inspection.matched.is_none());
    assert!(matches!(
        third.install_inspected("one", inspection.clone(), false),
        Err(LauncherError::UnofficialNeedsConsent { .. })
    ));
    assert!(harness.downloads_empty());
}

fn third_zip(harness: &Harness) -> String {
    let work = tempfile::tempdir().unwrap();
    let zip = crate::support::Zips::mod_zip(&work.path().join("o.zip"), "own", "thing", "1.0.0", 2, &[]);
    harness.server.replace("/zips/own-thing.zip", crate::support::Route::new(std::fs::read(zip).unwrap()));
    harness.server.url("/zips/own-thing.zip")
}

fn failing(status: u16) -> Route {
    let mut route = Route::new(Vec::new());
    route.status = Some(status);
    route
}

#[test]
fn a_mod_release_for_another_api_is_refused_before_any_download() {
    let harness = Harness::new();
    let docs = [harness.mod_document("alaydriem", "fly", false, true, "26.61.0", 3)];
    harness.publish(vec![harness.amml_release("26.60.1", 2, &["1.26.60.5"])], &docs);
    let dir = existing_instance(&harness, "one", "26.60.1");
    let before = InstanceFolder::hashes(&dir);
    let mut manager = harness.manager();
    let resolved =
        manager.catalogue_mut().resolve(&ModId::parse("@alaydriem/fly").unwrap(), 3, &AmmlLevel::Local).unwrap();
    match manager.install_mod("one", &resolved, &mut |_| {}) {
        Err(LauncherError::ApiMismatch { mod_api, amml_api, .. }) => assert_eq!((mod_api, amml_api), (3, 2)),
        other => panic!("{other:?}"),
    }
    assert_eq!(InstanceFolder::hashes(&dir), before);
    assert_eq!(harness.server.count("/zips/alaydriem-fly-26.61.0.zip"), 0);
}

#[test]
fn a_zip_that_holds_another_mod_than_the_one_asked_for_is_refused() {
    let harness = Harness::new();
    let real = harness.mod_document("amml", "modmanager", true, false, "26.60.1", 2);
    let stolen = RegistryTree::document("x", "y", false, true, real.versions.clone());
    harness.publish(vec![harness.amml_release("26.60.1", 2, &["1.26.60.5"])], &[real, stolen]);
    let dir = existing_instance(&harness, "one", "26.60.1");
    InstanceFolder { dir: dir.clone() }.with_mod(true, "amml", "modmanager", Some("26.60.0"), 2);
    let before = InstanceFolder::hashes(&dir);
    let mut manager = harness.manager();
    let resolved = manager.catalogue_mut().resolve(&ModId::parse("@x/y").unwrap(), 2, &AmmlLevel::Local).unwrap();
    match manager.install_mod("one", &resolved, &mut |_| {}) {
        Err(LauncherError::BadArchive { reason, .. }) => {
            assert!(reason.contains("@amml/modmanager") && reason.contains("@x/y"), "{reason}")
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(InstanceFolder::hashes(&dir), before);
    assert!(harness.downloads_empty());
}

#[test]
fn a_failed_official_index_page_fails_create_and_removes_the_instance() {
    let harness = Harness::new();
    standard(&harness);
    harness.server.replace("/index/api-2/0001.json", failing(500));
    let result = harness.manager().create(&request(&harness, "test-1"), &mut |_| {});
    assert!(matches!(result, Err(LauncherError::Http { .. })), "{result:?}");
    assert!(!harness.paths.instance("test-1").exists());
    assert!(harness.paths.gdk().versions().join("1.26.60.05").is_dir());
}

#[test]
fn a_failed_core_document_fails_create_and_removes_the_instance() {
    let harness = Harness::new();
    standard(&harness);
    harness.server.replace("/mods/@amml/modmanager.json", failing(500));
    let result = harness.manager().create(&request(&harness, "test-1"), &mut |_| {});
    assert!(matches!(result, Err(LauncherError::Http { .. })), "{result:?}");
    assert!(!harness.paths.instance("test-1").exists());
}

#[test]
fn a_failed_default_document_is_a_skipped_mod() {
    let harness = Harness::new();
    standard(&harness);
    harness.server.replace("/mods/@alaydriem/zoom.json", failing(500));
    let outcome = harness.manager().create(&request(&harness, "test-1"), &mut |_| {}).unwrap();
    assert_eq!(outcome.skipped_mods.len(), 1);
    assert_eq!(outcome.skipped_mods[0].0, "@alaydriem/zoom");
    assert_eq!(outcome.state.mods.len(), 1);
}

#[test]
fn a_failed_index_page_stops_adding_core_mods_to_an_instance() {
    let harness = Harness::new();
    standard(&harness);
    harness.server.replace("/index/api-2/0001.json", failing(500));
    let dir = existing_instance(&harness, "one", "26.60.1");
    let before = InstanceFolder::hashes(&dir);
    assert!(harness.manager().ensure_core_mods("one", &mut |_| {}).is_err());
    assert_eq!(InstanceFolder::hashes(&dir), before);
}

#[test]
fn a_core_mod_stays_core_when_the_registry_is_down_because_install_recorded_it() {
    let harness = Harness::new();
    standard(&harness);
    let dir = existing_instance(&harness, "one", "26.60.1");
    let mut manager = harness.manager();
    let resolved =
        manager.catalogue_mut().resolve(&ModId::parse("@amml/modmanager").unwrap(), 2, &AmmlLevel::Local).unwrap();
    manager.install_mod("one", &resolved, &mut |_| {}).unwrap();
    assert_eq!(LauncherBlockStore::read(&dir).unwrap().mods["@amml/modmanager"].core, Some(true));

    let mut dead = Route::new(Vec::new());
    dead.fail = true;
    harness.server.replace("/mods/@amml/modmanager.json", dead);
    std::fs::remove_dir_all(harness.paths.registry_cache()).unwrap();
    let before = InstanceFolder::hashes(&dir);
    let id = ModId::parse("@amml/modmanager").unwrap();
    assert!(matches!(manager.set_mod_enabled("one", &id, false), Err(LauncherError::CoreMod(_))));
    assert!(matches!(manager.remove_mod("one", &id), Err(LauncherError::CoreMod(_))));
    assert_eq!(InstanceFolder::hashes(&dir), before);
}

#[test]
fn an_official_mod_with_no_record_cannot_be_judged_while_the_registry_is_down() {
    let harness = Harness::new();
    standard(&harness);
    let dir = existing_instance(&harness, "one", "26.60.1");
    InstanceFolder { dir: dir.clone() }.with_mod(true, "amml", "modmanager", Some("26.60.1"), 2).with_mod(
        true,
        "me",
        "mine",
        Some("1.0.0"),
        2,
    );
    let entry = |source: ModSource| LauncherModEntry { version: Some("1.0.0".to_string()), source, core: None };
    LauncherBlockStore::set_mod(&dir, "@amml/modmanager", entry(ModSource::Registry(harness.server.base()))).unwrap();
    LauncherBlockStore::set_mod(&dir, "@me/mine", entry(ModSource::Local)).unwrap();
    let mut dead = Route::new(Vec::new());
    dead.fail = true;
    harness.server.replace("/mods/@amml/modmanager.json", dead.clone());
    harness.server.replace("/mods/@me/mine.json", dead);
    let _ = std::fs::remove_dir_all(harness.paths.registry_cache());
    let mut manager = harness.manager();

    let before = InstanceFolder::hashes(&dir);
    let official = ModId::parse("@amml/modmanager").unwrap();
    assert!(matches!(manager.set_mod_enabled("one", &official, false), Err(LauncherError::Offline { .. })));
    assert!(matches!(manager.remove_mod("one", &official), Err(LauncherError::Offline { .. })));
    assert_eq!(InstanceFolder::hashes(&dir), before);

    // a mod that never came from the official registry is not blocked by its being down
    manager.remove_mod("one", &ModId::parse("@me/mine").unwrap()).unwrap();
}

#[test]
fn an_update_resolves_from_the_registry_the_mod_came_from() {
    let harness = Harness::new();
    let first = harness.mod_document("x", "y", false, true, "26.60.9", 2);
    harness.publish(vec![harness.amml_release("26.60.1", 2, &["1.26.60.5"])], &[first]);
    let second = FakeServer::start(vec![]);
    let other_release = RegistryTree::release("26.60.5", 2, "https://example.test/y.zip", "aa", 1);
    RegistryTree::publish(
        &second,
        "Second",
        &RegistryTree::amml(vec![]),
        &[RegistryTree::document("x", "y", false, true, vec![other_release])],
    );
    existing_instance(&harness, "one", "26.60.1");
    let cache = tempfile::tempdir().unwrap();
    let downloads = tempfile::tempdir().unwrap();
    let catalogue = Catalogues::catalogue(
        vec![
            Catalogues::client_for(harness.official(), &cache.path().join("1")),
            Catalogues::client(&second, false, &cache.path().join("2")),
        ],
        downloads.path(),
    );
    let mut manager = harness.manager_with(catalogue);
    let id = ModId::parse("@x/y").unwrap();

    let from_second = manager.resolve_mod("one", &id, Some(&ModSource::Registry(second.base()))).unwrap();
    assert_eq!(
        (from_second.registry.base.as_str(), from_second.release.version.as_str()),
        (second.base().as_str(), "26.60.5")
    );
    let anywhere = manager.resolve_mod("one", &id, None).unwrap();
    assert_eq!(anywhere.release.version, "26.60.9");
    let local = manager.resolve_mod("one", &id, Some(&ModSource::Local)).unwrap();
    assert_eq!(local.release.version, "26.60.9");
    let gone = ModSource::Registry("https://gone.example/".to_string());
    assert!(matches!(manager.resolve_mod("one", &id, Some(&gone)), Err(LauncherError::UnknownMod(_))));
}

#[test]
fn a_name_with_a_leading_dot_is_refused_by_create() {
    let harness = Harness::new();
    standard(&harness);
    let result = harness.manager().create(&request(&harness, ".foo"), &mut |_| {});
    assert!(matches!(result, Err(LauncherError::Gdk(_))), "{result:?}");
    assert_eq!(harness.installer.calls(), 0);
    assert!(!harness.paths.gdk().instances().exists());
}

#[test]
fn install_mod_works_on_local_build_without_mods() {
    let harness = Harness::new();
    standard(&harness);
    let dir = harness.paths.instance("one");
    std::fs::create_dir_all(&dir).unwrap();
    InstanceFolder::create(&dir, "1.26.60.05").with_amml(Some("26.60.5+local")).with_amml_api("2");
    let mut manager = harness.manager();

    let resolved =
        manager.catalogue_mut().resolve(&ModId::parse("@alaydriem/peek").unwrap(), 2, &AmmlLevel::Local).unwrap();

    assert_eq!(manager.install_mod("one", &resolved, &mut |_| {}).unwrap(), ModChange::Installed);
}

#[test]
fn install_into_instance_uses_instance_amml_level() {
    let harness = Harness::new();
    let older = harness.mod_document("alaydriem", "gate", false, false, "1.0.0", 2).versions.remove(0);
    let mut newer = harness.mod_document("alaydriem", "gate", false, false, "2.0.0", 2).versions.remove(0);
    newer.min_amml = Some("26.62.0".to_string());
    let document = RegistryTree::document("alaydriem", "gate", false, false, vec![older, newer]);
    harness.publish(
        vec![harness.amml_release("26.60.5", 2, &["1.26.60.5"]), harness.amml_release("26.62.0", 2, &["1.26.62.1"])],
        &[document],
    );
    let dir = existing_instance(&harness, "one", "26.60.5");
    let mut manager = harness.manager();
    let id = ModId::parse("@alaydriem/gate").unwrap();

    let resolved = manager.resolve_mod("one", &id, None).unwrap();
    assert_eq!(resolved.release.version, "1.0.0");
    assert_eq!(manager.install_mod("one", &resolved, &mut |_| {}).unwrap(), ModChange::Installed);
    assert!(dir.join("mods").join("amml").join("@alaydriem").join("gate").join("amml.hcl").is_file());
    assert_eq!(harness.server.count("/zips/alaydriem-gate-2.0.0.zip"), 0);

    let newer_instance = existing_instance(&harness, "two", "26.62.0");
    assert!(newer_instance.is_dir());
    assert_eq!(manager.resolve_mod("two", &id, None).unwrap().release.version, "2.0.0");
}

fn local_zip(harness: &Harness, with_api: bool) -> std::path::PathBuf {
    let mut entries: Vec<(&str, &[u8])> = vec![
        ("amml.dll", b"loader"),
        ("amml-patch.exe", b"patcher"),
        ("amml/recipes/a.hcl", b"recipe"),
        ("amml/amml-version.txt", b"26.70.0"),
    ];
    if with_api {
        entries.push(("amml/amml-api.txt", b"2"));
    }
    crate::support::Zips::raw(&harness.work_dir().join("local-amml.zip"), &entries)
}

#[test]
fn a_local_zip_makes_a_local_instance_for_a_game_no_release_lists() {
    let harness = Harness::new();
    standard(&harness);
    let zip = local_zip(&harness, true);
    let mut asked = request(&harness, "test-1");
    asked.game = GameVersion::parse("1.26.70.1").unwrap();
    asked.amml_zip = Some(zip.clone());
    let outcome = harness.manager().create(&asked, &mut |_| {}).unwrap();

    let state = &outcome.state;
    assert_eq!(state.amml.version.as_deref(), Some("26.70.0+local"));
    assert!(state.amml.local);
    assert_eq!(state.amml.local_api, Some(2));
    assert!(state.folder.join("amml.dll").is_file());
    let block = LauncherBlockStore::read(&state.folder).unwrap();
    assert_eq!(block.amml.as_deref(), Some("26.70.0+local"));
    // a local build meets every minimum, so the default and core mods of the API are installed
    let ids: Vec<String> = state.mods.iter().map(|installed| installed.id.as_str()).collect();
    assert_eq!(ids, vec!["@alaydriem/zoom", "@amml/modmanager"]);
    // the caller's file is not the launcher's to delete
    assert!(zip.is_file());
}

#[test]
fn a_local_zip_without_an_api_is_refused_and_leaves_no_instance() {
    let harness = Harness::new();
    standard(&harness);
    let mut asked = request(&harness, "test-1");
    asked.game = GameVersion::parse("1.26.70.1").unwrap();
    asked.amml_zip = Some(local_zip(&harness, false));
    let result = harness.manager().create(&asked, &mut |_| {});
    assert!(matches!(result, Err(LauncherError::BadArchive { .. })), "{result:?}");
    assert!(!harness.paths.instance("test-1").exists());
}

// the core mod, one default mod and one optional mod
fn with_an_optional(harness: &Harness) {
    let amml = harness.amml_release("26.60.1", 2, &["1.26.60.5"]);
    let mut peek = harness.mod_document("alaydriem", "peek", false, false, "26.60.1", 2);
    peek.optional = true;
    let docs = [
        harness.mod_document("amml", "modmanager", true, false, "26.60.1", 2),
        harness.mod_document("alaydriem", "zoom", false, true, "26.60.1", 2),
        peek,
    ];
    harness.publish(vec![amml], &docs);
}

#[test]
fn create_installs_a_picked_optional_mod() {
    let harness = Harness::new();
    with_an_optional(&harness);
    let (ids, _) = picked_instance(&harness, Some(vec!["@alaydriem/peek".into()]));
    assert_eq!(ids, vec!["@alaydriem/peek", "@amml/modmanager"]);
    let block = LauncherBlockStore::read(&harness.paths.instance("test-1")).unwrap();
    assert_eq!(block.mods["@alaydriem/peek"].core, Some(false));
}

#[test]
fn create_without_a_pick_leaves_optional_mods_out() {
    let harness = Harness::new();
    with_an_optional(&harness);
    let (ids, steps) = picked_instance(&harness, None);
    assert_eq!(ids, vec!["@alaydriem/zoom", "@amml/modmanager"]);
    assert!(!steps.iter().any(|step| matches!(step, CoreProgress::InstallingMod { id } if id == "@alaydriem/peek")));
}

// A stopped instance named `name` with three mods; each mod's `config\keys.hcl` holds `<mod> keys`. Zoom is disabled.
fn copy_source(harness: &Harness, name: &str) -> std::path::PathBuf {
    let dir = harness.paths.instance(name);
    let folder = InstanceFolder::create(&dir, "1.26.60.05")
        .with_amml(Some("26.60.1"))
        .with_mod(true, "amml", "modmanager", Some("26.60.1"), 2)
        .with_mod(false, "alaydriem", "zoom", Some("26.60.1"), 2)
        .with_mod(true, "alaydriem", "peek", Some("26.60.1"), 2);
    for (enabled, namespace, mod_name) in
        [(true, "amml", "modmanager"), (false, "alaydriem", "zoom"), (true, "alaydriem", "peek")]
    {
        let keys = folder.mod_folder(enabled, namespace, mod_name).join("config").join("keys.hcl");
        std::fs::write(keys, format!("{mod_name} keys")).unwrap();
    }
    dir
}

fn copying(harness: &Harness, source: &str) -> NewInstanceRequest {
    let mut asked = request(harness, "test-1");
    asked.copy_from = Some(source.to_string());
    asked
}

fn keys(dir: &std::path::Path, enabled: bool, namespace: &str, name: &str) -> String {
    let side = if enabled { "amml" } else { "amml-disabled" };
    let path = dir.join("mods").join(side).join(format!("@{namespace}")).join(name).join("config").join("keys.hcl");
    std::fs::read_to_string(path).unwrap()
}

#[test]
fn create_copies_settings_from_source() {
    let harness = Harness::new();
    standard(&harness);
    copy_source(&harness, "source");
    let mut steps = Vec::new();

    let outcome = harness.manager().create(&copying(&harness, "source"), &mut |step| steps.push(step)).unwrap();

    let dir = harness.paths.instance("test-1");
    assert_eq!(keys(&dir, true, "amml", "modmanager"), "modmanager keys");
    assert_eq!(keys(&dir, false, "alaydriem", "zoom"), "zoom keys");
    assert!(steps.contains(&CoreProgress::CopyingSettings { id: "@amml/modmanager".to_string() }));
    // the copy comes before the end of the job
    assert_eq!(steps.last(), Some(&CoreProgress::Done));
    assert_eq!(outcome.state.mods.len(), 2);
}

#[test]
fn create_disables_what_source_disabled() {
    let harness = Harness::new();
    standard(&harness);
    copy_source(&harness, "source");

    let outcome = harness.manager().create(&copying(&harness, "source"), &mut |_| {}).unwrap();

    let zoom = outcome.state.mods.iter().find(|installed| installed.id.name == "zoom").unwrap();
    assert!(!zoom.enabled);
    let manager = outcome.state.mods.iter().find(|installed| installed.id.name == "modmanager").unwrap();
    assert!(manager.enabled);
}

#[test]
fn create_refuses_running_source_before_any_change() {
    let harness = Harness::new();
    standard(&harness);
    let source = copy_source(&harness, "source");
    harness.processes.start(7, source.join("Minecraft.Windows.exe"));

    let result = harness.manager().create(&copying(&harness, "source"), &mut |_| {});

    assert!(matches!(result, Err(LauncherError::InstanceRunning(ref name)) if name == "source"), "{result:?}");
    assert_eq!(harness.installer.calls(), 0);
    assert!(!harness.paths.instance("test-1").exists());
}

#[test]
fn create_refuses_missing_or_same_source() {
    let harness = Harness::new();
    standard(&harness);

    let missing = harness.manager().create(&copying(&harness, "nope"), &mut |_| {});
    let same = harness.manager().create(&copying(&harness, "TEST-1"), &mut |_| {});

    assert!(matches!(missing, Err(LauncherError::NotAnInstance(_))), "{missing:?}");
    assert!(matches!(same, Err(LauncherError::SameInstance { .. })), "{same:?}");
    assert_eq!(harness.installer.calls(), 0);
    assert!(!harness.paths.instance("test-1").exists());
}

#[test]
fn create_reports_unlisted_source_mod() {
    let harness = Harness::new();
    standard(&harness);
    copy_source(&harness, "source");

    let outcome = harness.manager().create(&copying(&harness, "source"), &mut |_| {}).unwrap();

    assert_eq!(outcome.not_copied, vec![("@alaydriem/peek".to_string(), NotCopiedReason::NotInNewInstanceList)]);
}

#[test]
fn create_reports_failed_mod() {
    let harness = Harness::new();
    standard(&harness);
    copy_source(&harness, "source");
    harness.corrupt_zip("alaydriem-zoom-26.60.1.zip");

    let outcome = harness.manager().create(&copying(&harness, "source"), &mut |_| {}).unwrap();

    let zoom = outcome.not_copied.iter().find(|(id, _)| id == "@alaydriem/zoom").unwrap();
    assert!(matches!(&zoom.1, NotCopiedReason::FailedToInstall(reason) if reason.contains("checksum")), "{zoom:?}");
}

#[test]
fn source_started_during_create_removes_instance() {
    let harness = Harness::new();
    standard(&harness);
    let source = copy_source(&harness, "source");
    let before = InstanceFolder::hashes(&source);
    let processes = harness.processes.clone();
    let exe = source.join("Minecraft.Windows.exe");

    let result = harness.manager().create(&copying(&harness, "source"), &mut |step| {
        if matches!(step, CoreProgress::InstallingMod { .. }) {
            processes.start(9, exe.clone());
        }
    });

    assert!(matches!(result, Err(LauncherError::InstanceRunning(_))), "{result:?}");
    assert!(!harness.paths.instance("test-1").exists());
    assert_eq!(InstanceFolder::hashes(&source), before);
}

// A stopped instance with the core mod and zoom, both on; each `keys.hcl` holds `target <mod> keys`.
fn copy_target(harness: &Harness, name: &str) -> std::path::PathBuf {
    let dir = harness.paths.instance(name);
    let folder = InstanceFolder::create(&dir, "1.26.60.05")
        .with_amml(Some("26.60.1"))
        .with_mod(true, "amml", "modmanager", Some("26.60.1"), 2)
        .with_mod(true, "alaydriem", "zoom", Some("26.60.1"), 2);
    for (namespace, mod_name) in [("amml", "modmanager"), ("alaydriem", "zoom")] {
        let keys = folder.mod_folder(true, namespace, mod_name).join("config").join("keys.hcl");
        std::fs::write(keys, format!("target {mod_name} keys")).unwrap();
    }
    dir
}

#[test]
fn copy_settings_replaces_target_settings() {
    let harness = Harness::new();
    copy_source(&harness, "source");
    let target = copy_target(&harness, "target");

    let mut steps = Vec::new();

    harness.manager().copy_settings("source", "target", &mut |step| steps.push(step)).unwrap();

    assert_eq!(keys(&target, true, "amml", "modmanager"), "modmanager keys");
    assert_eq!(keys(&target, true, "alaydriem", "zoom"), "zoom keys");
    assert_eq!(steps.last(), Some(&CoreProgress::Done));
}

#[test]
fn copy_settings_keeps_target_enabled_state() {
    let harness = Harness::new();
    copy_source(&harness, "source");
    let target = copy_target(&harness, "target");

    harness.manager().copy_settings("source", "target", &mut |_| {}).unwrap();

    let state = InstanceReader::read(&target).unwrap();
    assert!(state.mods.iter().all(|installed| installed.enabled), "{:?}", state.mods);
}

#[test]
fn copy_settings_reports_not_in_target() {
    let harness = Harness::new();
    copy_source(&harness, "source");
    copy_target(&harness, "target");

    let not_copied = harness.manager().copy_settings("source", "target", &mut |_| {}).unwrap();

    assert_eq!(not_copied, vec![("@alaydriem/peek".to_string(), NotCopiedReason::NotInTarget)]);
}

#[test]
fn copy_settings_refuses_running_source() {
    let harness = Harness::new();
    let source = copy_source(&harness, "source");
    let target = copy_target(&harness, "target");
    harness.processes.start(3, source.join("Minecraft.Windows.exe"));
    let before = (InstanceFolder::hashes(&source), InstanceFolder::hashes(&target));

    let result = harness.manager().copy_settings("source", "target", &mut |_| {});

    assert!(matches!(result, Err(LauncherError::InstanceRunning(ref name)) if name == "source"), "{result:?}");
    assert_eq!((InstanceFolder::hashes(&source), InstanceFolder::hashes(&target)), before);
}

#[test]
fn copy_settings_refuses_running_target() {
    let harness = Harness::new();
    copy_source(&harness, "source");
    let target = copy_target(&harness, "target");
    harness.processes.start(4, target.join("Minecraft.Windows.exe"));
    let before = InstanceFolder::hashes(&target);

    let result = harness.manager().copy_settings("source", "target", &mut |_| {});

    assert!(matches!(result, Err(LauncherError::InstanceRunning(ref name)) if name == "target"), "{result:?}");
    assert_eq!(InstanceFolder::hashes(&target), before);
}

#[test]
fn copy_settings_refuses_same_instance() {
    let harness = Harness::new();
    copy_source(&harness, "source");

    let result = harness.manager().copy_settings("source", "Source", &mut |_| {});

    assert!(matches!(result, Err(LauncherError::SameInstance { .. })), "{result:?}");
}

#[test]
fn preview_changes_nothing() {
    let harness = Harness::new();
    let source = copy_source(&harness, "source");
    let target = copy_target(&harness, "target");
    let before = (InstanceFolder::hashes(&source), InstanceFolder::hashes(&target));

    let plan = harness.manager().settings_copy_preview("source", "target").unwrap();

    let copied: Vec<String> = plan.copied.iter().map(|row| row.id.as_str()).collect();
    assert_eq!(copied, vec!["@alaydriem/zoom", "@amml/modmanager"]);
    assert_eq!(plan.not_copied, vec![(ModId::parse("@alaydriem/peek").unwrap(), NotCopiedReason::NotInTarget)]);
    assert_eq!((InstanceFolder::hashes(&source), InstanceFolder::hashes(&target)), before);
}

#[test]
fn new_instance_mods_from_lists_only_the_sources_offered_mods() {
    let harness = Harness::new();
    with_an_optional(&harness);
    // the source has the core mod, peek (optional here) and zoom (default) off; nothing else
    copy_source(&harness, "source");

    let mods = harness.manager().new_instance_mods_from("source", &game()).unwrap();

    assert_eq!(mods, vec!["@alaydriem/peek", "@alaydriem/zoom", "@amml/modmanager"]);
}

#[test]
fn new_instance_mods_from_leaves_out_a_mod_the_list_does_not_offer() {
    let harness = Harness::new();
    standard(&harness);
    copy_source(&harness, "source");

    let mods = harness.manager().new_instance_mods_from("source", &game()).unwrap();

    assert_eq!(mods, vec!["@alaydriem/zoom", "@amml/modmanager"]);
}

#[test]
fn a_mod_installed_early_records_the_official_base() {
    let harness = Harness::new();
    let amml = harness.amml_release("26.60.1", 2, &["1.26.60.5"]);
    let docs = [harness.mod_document("alaydriem", "zoom", false, true, "26.60.1", 2)];
    let tree = RegistryTree::build("Official", &RegistryTree::amml(vec![amml]), &docs);
    RegistryTree::serve_below(&harness.server, "preview/", &tree);
    let client = Catalogues::client_for(harness.official().early(), &harness.paths.registry_cache());
    let catalogue = Catalogues::catalogue(vec![client], &harness.paths.gdk().downloads());

    let outcome = harness.manager_with(catalogue).create(&request(&harness, "test-1"), &mut |_| {}).unwrap();

    let official = ModSource::Registry(harness.server.base());
    assert_eq!(outcome.state.mods.len(), 1);
    assert_eq!(outcome.state.mods[0].source, official);
    let block = LauncherBlockStore::read(&outcome.state.folder).unwrap();
    assert_eq!(block.mods["@alaydriem/zoom"].source, official);
    assert_eq!(harness.server.count("/preview/registry.json"), 1);
    assert_eq!(harness.server.count("/registry.json"), 0);
}
