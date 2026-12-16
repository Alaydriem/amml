use std::ffi::OsString;
use std::path::{Path, PathBuf};

use amml::{TempRedirect, TempRedirectError};

fn variables() -> [Option<OsString>; 2] {
    TempRedirect::VARIABLES.map(std::env::var_os)
}

fn assert_points_at(folder: &Path) {
    for name in TempRedirect::VARIABLES {
        assert_eq!(std::env::var_os(name), Some(folder.as_os_str().to_os_string()), "{name}");
    }
    assert_eq!(std::env::temp_dir(), folder);
}

#[test]
fn install_points_both_variables_and_temp_dir_at_the_folder() {
    let root = tempfile::tempdir().unwrap();
    let folder = root.path().join("a").join("b");

    let installed = TempRedirect::new(folder.clone()).install().unwrap();

    assert!(installed.is_absolute());
    assert!(installed.is_dir());
    assert_eq!(installed, std::path::absolute(&folder).unwrap());
    assert_points_at(&installed);
}

#[test]
fn install_keeps_files_already_in_the_folder() {
    let root = tempfile::tempdir().unwrap();
    let folder = root.path().join("temp");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("keep.txt"), b"blob cache").unwrap();

    TempRedirect::new(folder.clone()).install().unwrap();

    assert_eq!(std::fs::read(folder.join("keep.txt")).unwrap(), b"blob cache");
}

#[test]
fn install_on_a_file_path_fails_and_keeps_the_variables() {
    let root = tempfile::tempdir().unwrap();
    let file = root.path().join("file");
    std::fs::write(&file, b"x").unwrap();
    let before = variables();

    let result = TempRedirect::new(file.join("temp")).install();

    assert!(matches!(result, Err(TempRedirectError::Folder { .. })), "{result:?}");
    assert_eq!(variables(), before);
}

#[test]
fn install_makes_a_relative_folder_absolute() {
    let root = tempfile::tempdir().unwrap();
    std::env::set_current_dir(root.path()).unwrap();

    let installed = TempRedirect::new(PathBuf::from(r"rel\temp")).install().unwrap();

    assert!(installed.is_absolute());
    assert!(installed.ends_with(r"rel\temp"));
    assert_points_at(&installed);
}

#[test]
fn install_round_trips_a_non_ascii_path() {
    let root = tempfile::tempdir().unwrap();
    let folder = root.path().join("Zoë").join("temp");

    let installed = TempRedirect::new(folder).install().unwrap();

    assert!(installed.to_string_lossy().contains("Zoë"));
    assert_points_at(&installed);
}
