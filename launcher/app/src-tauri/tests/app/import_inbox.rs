use amml_launcher_app_lib::app::ImportInbox;
use std::path::Path;

fn file(dir: &Path, name: &str) -> String {
    let path = dir.join(name);
    std::fs::write(&path, b"zip").unwrap();
    path.display().to_string()
}

#[test]
fn inbox_keeps_only_import_extensions() {
    let dir = tempfile::tempdir().unwrap();
    let inbox = ImportInbox::new();
    let args = vec![
        "C:\\Program Files\\AMML\\amml-launcher-app.exe".to_string(),
        file(dir.path(), "a.mcpack"),
        file(dir.path(), "b.MCWORLD"),
        file(dir.path(), "c.mcaddon"),
        file(dir.path(), "notes.txt"),
        file(dir.path(), "mod.zip"),
    ];

    assert_eq!(inbox.push_args(&args, dir.path()), 3);
    let names: Vec<String> =
        inbox.take().iter().map(|path| path.file_name().unwrap().to_string_lossy().to_string()).collect();
    assert_eq!(names, vec!["a.mcpack", "b.MCWORLD", "c.mcaddon"]);
    assert!(inbox.take().is_empty());
}

#[test]
fn inbox_drops_duplicate_paths() {
    let dir = tempfile::tempdir().unwrap();
    let inbox = ImportInbox::new();
    let one = file(dir.path(), "a.mcpack");

    inbox.push_args(std::slice::from_ref(&one), dir.path());
    let added = inbox.push_args(&[one.to_uppercase(), "a.mcpack".to_string()], dir.path());

    assert_eq!(added, 0);
    assert_eq!(inbox.take().len(), 1);
}

#[test]
fn inbox_drops_missing_files() {
    let dir = tempfile::tempdir().unwrap();
    let inbox = ImportInbox::new();

    let added = inbox.push_args(&[dir.path().join("gone.mcworld").display().to_string()], dir.path());

    assert_eq!(added, 0);
    assert!(inbox.take().is_empty());
}
