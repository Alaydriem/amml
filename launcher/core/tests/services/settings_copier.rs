use crate::support::InstanceFolder;
use amml_launcher_core::{
    CoreProgress, InstanceReader, InstanceState, ModId, NotCopiedReason, SettingsCopier, SettingsCopyPlan,
};
use std::os::windows::fs::OpenOptionsExt;
use std::path::Path;

fn id(name: &str) -> ModId {
    ModId::from_parts("alaydriem", name).unwrap()
}

fn instance(root: &Path, name: &str) -> InstanceFolder {
    InstanceFolder::create(&root.join(name), "1.26.60.05")
}

fn read(folder: &InstanceFolder) -> InstanceState {
    InstanceReader::read(&folder.dir).unwrap()
}

fn plan(source: &InstanceFolder, target: &InstanceFolder) -> SettingsCopyPlan {
    SettingsCopier::plan(&read(source), &read(target), |_| NotCopiedReason::NotInTarget)
}

fn write(path: &Path, bytes: &[u8]) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
}

fn copy(plan: &SettingsCopyPlan) -> Vec<CoreProgress> {
    let mut events = Vec::new();
    SettingsCopier::copy(plan, &mut |event| events.push(event)).unwrap();
    events
}

#[test]
fn copies_config_and_data_byte_for_byte() {
    let root = tempfile::tempdir().unwrap();
    let source = instance(root.path(), "source").with_mod(true, "alaydriem", "minimap", Some("1.0.0"), 2);
    let target = instance(root.path(), "target").with_mod(true, "alaydriem", "minimap", Some("1.1.0"), 2);
    let from = source.mod_folder(true, "alaydriem", "minimap");
    write(&from.join("config").join("keys.hcl"), b"player keys");
    write(&from.join("data").join("servers").join("tile.bin"), b"tile");
    std::fs::remove_file(from.join("data").join("db.bin")).unwrap();

    let plan = plan(&source, &target);
    let events = copy(&plan);

    let to = target.mod_folder(true, "alaydriem", "minimap");
    assert_eq!(std::fs::read(to.join("config").join("keys.hcl")).unwrap(), b"player keys");
    assert_eq!(std::fs::read(to.join("data").join("servers").join("tile.bin")).unwrap(), b"tile");
    // the target's own data file is gone: the source's folder replaced it
    assert!(!to.join("data").join("db.bin").exists());
    assert_eq!(std::fs::read(to.join("minimap.dll")).unwrap(), b"old dll");
    assert_eq!(events, vec![CoreProgress::CopyingSettings { id: id("minimap").as_str() }]);
    assert_eq!(plan.copied[0].parts, vec!["config", "data"]);
}

#[test]
fn source_file_replaces_package_file() {
    let root = tempfile::tempdir().unwrap();
    let source = instance(root.path(), "source").with_mod(true, "alaydriem", "zoom", Some("1.0.0"), 2);
    let target = instance(root.path(), "target").with_mod(true, "alaydriem", "zoom", Some("1.0.0"), 2);
    write(&source.mod_folder(true, "alaydriem", "zoom").join("config").join("keys.hcl"), b"player keys");
    write(&target.mod_folder(true, "alaydriem", "zoom").join("config").join("keys.hcl"), b"package keys");

    copy(&plan(&source, &target));

    let keys = target.mod_folder(true, "alaydriem", "zoom").join("config").join("keys.hcl");
    assert_eq!(std::fs::read(keys).unwrap(), b"player keys");
}

#[test]
fn mod_with_no_folders_is_left_out() {
    let root = tempfile::tempdir().unwrap();
    let source = instance(root.path(), "source").with_mod(true, "alaydriem", "zoom", Some("1.0.0"), 2).with_mod(
        true,
        "alaydriem",
        "peek",
        Some("1.0.0"),
        2,
    );
    let target = instance(root.path(), "target").with_mod(true, "alaydriem", "zoom", Some("1.0.0"), 2);
    for name in ["zoom", "peek"] {
        let folder = source.mod_folder(true, "alaydriem", name);
        std::fs::remove_dir_all(folder.join("config")).unwrap();
        std::fs::remove_dir_all(folder.join("data")).unwrap();
    }

    let plan = plan(&source, &target);

    assert!(plan.copied.is_empty());
    assert!(plan.not_copied.is_empty());
}

#[test]
fn only_present_parts_are_copied() {
    let root = tempfile::tempdir().unwrap();
    let source = instance(root.path(), "source").with_mod(true, "alaydriem", "minimap", Some("1.0.0"), 2);
    let target = instance(root.path(), "target").with_mod(true, "alaydriem", "minimap", Some("1.0.0"), 2);
    std::fs::remove_dir_all(source.mod_folder(true, "alaydriem", "minimap").join("config")).unwrap();
    let to = target.mod_folder(true, "alaydriem", "minimap");
    write(&to.join("config").join("keys.hcl"), b"target keys");

    let plan = plan(&source, &target);
    copy(&plan);

    assert_eq!(plan.copied[0].parts, vec!["data"]);
    assert_eq!(std::fs::read(to.join("config").join("keys.hcl")).unwrap(), b"target keys");
}

#[test]
fn finds_target_mod_in_disabled_folder() {
    let root = tempfile::tempdir().unwrap();
    let source = instance(root.path(), "source").with_mod(true, "alaydriem", "zoom", Some("1.0.0"), 2);
    let target = instance(root.path(), "target").with_mod(false, "alaydriem", "zoom", Some("1.0.0"), 2);
    write(&source.mod_folder(true, "alaydriem", "zoom").join("config").join("keys.hcl"), b"player keys");

    copy(&plan(&source, &target));

    let keys = target.mod_folder(false, "alaydriem", "zoom").join("config").join("keys.hcl");
    assert_eq!(std::fs::read(keys).unwrap(), b"player keys");
    assert!(!target.mod_folder(true, "alaydriem", "zoom").exists());
}

#[test]
fn missing_target_mod_is_not_copied_with_the_given_reason() {
    let root = tempfile::tempdir().unwrap();
    let source = instance(root.path(), "source").with_mod(true, "alaydriem", "stratum", Some("1.0.0"), 2);
    let target = instance(root.path(), "target");

    let plan = SettingsCopier::plan(&read(&source), &read(&target), |_| NotCopiedReason::NotInNewInstanceList);

    assert!(plan.copied.is_empty());
    assert_eq!(plan.not_copied, vec![(id("stratum"), NotCopiedReason::NotInNewInstanceList)]);
}

#[test]
fn failure_restores_target_and_leaves_no_aside() {
    let root = tempfile::tempdir().unwrap();
    let source = instance(root.path(), "source").with_mod(true, "alaydriem", "heads", Some("1.0.0"), 2).with_mod(
        true,
        "alaydriem",
        "zoom",
        Some("1.0.0"),
        2,
    );
    let target = instance(root.path(), "target").with_mod(true, "alaydriem", "heads", Some("1.0.0"), 2).with_mod(
        true,
        "alaydriem",
        "zoom",
        Some("1.0.0"),
        2,
    );
    write(&source.mod_folder(true, "alaydriem", "heads").join("config").join("keys.hcl"), b"player heads");
    let before = InstanceFolder::hashes(&target.dir);

    let plan = plan(&source, &target);
    // heads is copied before zoom, so the undo has a finished mod to put back
    assert_eq!(plan.copied.iter().map(|row| row.id.name.as_str()).collect::<Vec<_>>(), vec!["heads", "zoom"]);
    // the second mod's source file cannot be read, after the first mod was copied
    let locked = source.mod_folder(true, "alaydriem", "zoom").join("data").join("db.bin");
    let held = std::fs::OpenOptions::new().read(true).share_mode(0).open(&locked).unwrap();
    let result = SettingsCopier::copy(&plan, &mut |_| {});
    drop(held);

    assert!(result.is_err());
    assert_eq!(InstanceFolder::hashes(&target.dir), before);
    assert!(InstanceFolder::names(&target.dir).iter().all(|name| !name.contains("-old-")));
}

#[test]
fn stale_aside_name_does_not_block() {
    let root = tempfile::tempdir().unwrap();
    let source = instance(root.path(), "source").with_mod(true, "alaydriem", "zoom", Some("1.0.0"), 2);
    let target = instance(root.path(), "target").with_mod(true, "alaydriem", "zoom", Some("1.0.0"), 2);
    write(&source.mod_folder(true, "alaydriem", "zoom").join("config").join("keys.hcl"), b"player keys");
    let to = target.mod_folder(true, "alaydriem", "zoom");
    write(&to.join(".config-old-stale").join("left.txt"), b"left from a crash");

    copy(&plan(&source, &target));

    assert_eq!(std::fs::read(to.join("config").join("keys.hcl")).unwrap(), b"player keys");
    assert!(to.join(".config-old-stale").join("left.txt").is_file());
}

#[test]
fn source_is_unchanged() {
    let root = tempfile::tempdir().unwrap();
    let source = instance(root.path(), "source").with_mod(true, "alaydriem", "minimap", Some("1.0.0"), 2).with_mod(
        false,
        "alaydriem",
        "zoom",
        Some("1.0.0"),
        2,
    );
    let target = instance(root.path(), "target").with_mod(true, "alaydriem", "minimap", Some("1.0.0"), 2).with_mod(
        true,
        "alaydriem",
        "zoom",
        Some("1.0.0"),
        2,
    );
    let before = InstanceFolder::hashes(&source.dir);

    copy(&plan(&source, &target));

    assert_eq!(InstanceFolder::hashes(&source.dir), before);
}
