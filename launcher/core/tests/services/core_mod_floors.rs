use crate::support::{FakePatcher, FakeProcesses, InstanceFolder, Zips};
use amml_launcher_core::{AmmlInstaller, CoreModFloor, CoreModFloors, InstanceGuard, ModId, VerifiedFile};
use std::path::Path;
use std::sync::Arc;

fn floor(id: &str, version: &str) -> CoreModFloor {
    CoreModFloor { id: ModId::parse(id).unwrap(), version: version.to_string() }
}

fn write(instance: &Path, text: &str) {
    std::fs::create_dir_all(instance.join("amml")).unwrap();
    std::fs::write(instance.join("amml").join("core-mods.txt"), text).unwrap();
}

#[test]
fn a_bad_floor_line_is_skipped_and_no_file_is_empty() {
    let root = tempfile::tempdir().unwrap();
    assert_eq!(CoreModFloors::read(root.path()), Vec::new());

    write(
        root.path(),
        "@amml/modmanager 26.71.2\r\n\r\nnot-an-id 1.0.0\n@a/b\n@a/c soon\n@a/d 1.0.0 extra\n@a/e 1.2.3\n",
    );
    assert_eq!(CoreModFloors::read(root.path()), vec![floor("@amml/modmanager", "26.71.2"), floor("@a/e", "1.2.3")]);
}

#[test]
fn the_floor_file_is_read_up_to_its_line_limit() {
    let root = tempfile::tempdir().unwrap();
    let text: String = (0..20).map(|index| format!("@a/m{index} 1.0.0\n")).collect();
    write(root.path(), &text);

    let floors = CoreModFloors::read(root.path());

    assert_eq!(floors.len(), 16);
    assert_eq!(floors.last(), Some(&floor("@a/m15", "1.0.0")));
}

#[test]
fn the_floor_file_follows_the_amml() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("one");
    InstanceFolder::create(&dir, "1.26.60.05").with_amml(Some("26.60.0"));
    let file = dir.join("amml").join("core-mods.txt");
    let installer = AmmlInstaller::new(FakePatcher::new(), InstanceGuard::new(Arc::new(FakeProcesses::new())));
    let with = VerifiedFile {
        path: Zips::amml_zip_with_floors(&root.path().join("with.zip"), "26.60.1", "@amml/modmanager 26.60.1\n"),
        sha256: String::new(),
    };
    let without =
        VerifiedFile { path: Zips::amml_zip(&root.path().join("without.zip"), "26.60.2", true), sha256: String::new() };

    installer.install(&dir, "one", &with, &mut |_| {}).unwrap();
    assert_eq!(CoreModFloors::read(&dir), vec![floor("@amml/modmanager", "26.60.1")]);

    installer.place(&dir, "one", &without, &mut |_| {}).unwrap().undo();
    assert_eq!(CoreModFloors::read(&dir), vec![floor("@amml/modmanager", "26.60.1")]);

    installer.install(&dir, "one", &without, &mut |_| {}).unwrap();
    assert!(!file.exists());
    assert!(InstanceFolder::names(&dir).iter().all(|name| !name.contains(".old-")));

    installer.place(&dir, "one", &with, &mut |_| {}).unwrap().undo();
    assert!(!file.exists());
}
