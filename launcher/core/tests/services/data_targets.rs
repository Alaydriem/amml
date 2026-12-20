use crate::support::Roots;
use amml_gdk::GameVersion;
use amml_launcher_core::{AmmlState, DataTargets, InstanceState, LauncherSettings};
use std::path::{Path, PathBuf};

fn state(root: &Path, name: &str, data_dir: Option<PathBuf>) -> InstanceState {
    InstanceState {
        name: name.to_string(),
        folder: root.join("instances").join(name),
        game: GameVersion::parse("1.26.60.05").unwrap(),
        preview: false,
        amml: AmmlState { version: None, installed: true, local: false, local_api: None },
        mods: Vec::new(),
        data_dir,
        managed: true,
    }
}

fn settings() -> LauncherSettings {
    LauncherSettings::new(Vec::new(), false, None)
}

#[test]
fn shared_target_listed_first_even_when_empty() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let own = state(root, "a-own", Some(root.join("instances").join("a-own")));
    let targets = DataTargets::new(Roots::paths(root)).list(&settings(), &[own]);
    assert_eq!(targets.len(), 2);
    assert_eq!(targets[0].id, "shared");
    assert!(targets[0].shared);
    assert!(targets[0].instances.is_empty());
    assert_eq!(targets[0].folder, root.join("data"));
    assert_eq!(targets[1].id, "own:a-own");
}

#[test]
fn instances_on_same_folder_group() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let shared = root.join("data");
    let upper = PathBuf::from(format!("{}\\", shared.to_string_lossy().to_uppercase()));
    let one = state(root, "one", Some(shared.clone()));
    let two = state(root, "two", Some(upper));
    let three = state(root, "three", None);
    let targets = DataTargets::new(Roots::paths(root)).list(&settings(), &[two, one, three]);
    assert_eq!(targets.len(), 1);
    assert_eq!(targets[0].instances, vec!["one".to_string(), "three".to_string(), "two".to_string()]);
}

#[test]
fn own_data_dot_is_own_target() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let folder = root.join("instances").join("solo");
    let solo = state(root, "solo", Some(folder.join(".")));
    let paths = Roots::paths(root);
    let target = DataTargets::new(paths).for_instance(&settings(), &[solo], "solo").unwrap();
    assert!(!target.shared);
    assert_eq!(target.id, "own:solo");
    assert_eq!(target.instances, vec!["solo".to_string()]);
    assert_eq!(target.bedrock(), target.folder.join("Minecraft Bedrock"));
}

#[test]
fn test_data_folder_is_own_not_shared() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let lab = state(root, "lab-test", Some(root.join("test-data").join("lab-test")));
    let targets = DataTargets::new(Roots::paths(root)).list(&settings(), &[lab]);
    assert_eq!(targets.len(), 2);
    assert!(!targets[1].shared);
    assert_eq!(targets[1].instances, vec!["lab-test".to_string()]);
}

#[test]
fn own_instance_named_shared_is_its_own_target() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let named = state(root, "shared", Some(root.join("instances").join("shared")));
    let targets = DataTargets::new(Roots::paths(root)).list(&settings(), &[named]);
    assert_eq!(targets.len(), 2);
    assert_eq!(targets[0].id, "shared");
    assert!(targets[0].instances.is_empty());
    assert_ne!(targets[1].id, "shared");
    assert_eq!(targets[1].instances, vec!["shared".to_string()]);
}
