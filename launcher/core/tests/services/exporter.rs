use crate::support::FixedSpace;
use amml_launcher_core::{DataReader, DataTarget, ExportItem, Exporter, ImportReviewer, LauncherError, ReviewItem};
use std::cell::Cell;
use std::fs;
use std::path::Path;
use std::sync::Arc;
use zip::ZipArchive;

fn world(root: &Path) -> std::path::PathBuf {
    let folder = root.join("AbCdEf12345=");
    fs::create_dir_all(folder.join("db")).unwrap();
    fs::write(folder.join("level.dat"), vec![7u8; 3000]).unwrap();
    fs::write(folder.join("levelname.txt"), "Tree Farm").unwrap();
    fs::write(folder.join("db").join("000005.ldb"), vec![1u8; 5000]).unwrap();
    folder
}

fn names(file: &Path) -> Vec<String> {
    let mut zip = ZipArchive::new(fs::File::open(file).unwrap()).unwrap();
    (0..zip.len()).map(|index| zip.by_index_raw(index).unwrap().name().unwrap().to_string()).collect()
}

#[test]
fn a_world_folder_zips_with_its_content_at_the_root() {
    let dir = tempfile::tempdir().unwrap();
    let folder = world(dir.path());
    let dest = dir.path().join("Tree Farm.mcworld");

    let written = Exporter::new().export(&folder, &dest, &mut |_, _| {}, &|| false).unwrap();

    assert_eq!(written, 8009);
    assert_eq!(Exporter::size(&folder).unwrap(), 8009);
    let mut listed = names(&dest);
    listed.sort();
    assert_eq!(listed, vec!["db/", "db/000005.ldb", "level.dat", "levelname.txt"]);
    assert!(!dir.path().join("Tree Farm.mcworld.part").exists());
}

#[test]
fn a_cancel_leaves_no_part_file() {
    let dir = tempfile::tempdir().unwrap();
    let folder = world(dir.path());
    let dest = dir.path().join("out.mcworld");
    let calls = Cell::new(0);

    let result = Exporter::new().export(&folder, &dest, &mut |_, _| {}, &|| {
        calls.set(calls.get() + 1);
        calls.get() > 2
    });

    assert!(matches!(result, Err(LauncherError::Gdk(amml_gdk::GdkError::Cancelled))));
    assert!(!dest.exists());
    assert!(!dir.path().join("out.mcworld.part").exists());
}

#[test]
fn an_export_over_an_existing_file_replaces_it() {
    let dir = tempfile::tempdir().unwrap();
    let folder = world(dir.path());
    let dest = dir.path().join("out.mcworld");
    fs::write(&dest, "old").unwrap();

    Exporter::new().export(&folder, &dest, &mut |_, _| {}, &|| false).unwrap();

    assert_eq!(names(&dest).len(), 4);
}

#[test]
fn progress_ends_at_the_total() {
    let dir = tempfile::tempdir().unwrap();
    let folder = world(dir.path());
    let mut last = (1, 0);

    Exporter::new()
        .export(&folder, &dir.path().join("out.mcworld"), &mut |done, total| last = (done, total), &|| false)
        .unwrap();

    assert_eq!(last, (8009, 8009));
}

#[test]
fn file_names_are_safe_for_windows() {
    assert_eq!(Exporter::file_name("a/b:c?", ExportItem::World), "a_b_c_.mcworld");
    assert_eq!(Exporter::file_name("CON", ExportItem::Pack), "CON_.mcpack");
    assert_eq!(Exporter::file_name("  ...  ", ExportItem::World), "world.mcworld");
    assert_eq!(Exporter::file_name("Tree Farm Rusty's", ExportItem::World), "Tree Farm Rusty's.mcworld");
    assert_eq!(Exporter::file_name("Pack. ", ExportItem::Pack), "Pack.mcpack");
}

fn reviewed(file: &Path, root: &Path) -> Vec<ReviewItem> {
    let target = DataTarget {
        id: "shared".to_string(),
        folder: root.join("data"),
        shared: true,
        instances: vec!["a".to_string()],
    };
    let review = ImportReviewer::new(DataReader::new(), Arc::new(FixedSpace::new(u64::MAX / 4)))
        .review(&[file.to_path_buf()], &target);
    assert!(review.files[0].refused.is_none(), "{:?}", review.files[0].refused);
    review.files[0].items.clone()
}

#[test]
fn an_exported_world_reviews_as_the_same_world() {
    let dir = tempfile::tempdir().unwrap();
    let folder = world(dir.path());
    let dest = dir.path().join("Tree Farm.mcworld");
    Exporter::new().export(&folder, &dest, &mut |_, _| {}, &|| false).unwrap();

    let items = reviewed(&dest, dir.path());

    assert!(matches!(&items[..], [ReviewItem::World { name, bytes: 8009, .. }] if name == "Tree Farm"), "{items:?}");
}

#[test]
fn an_exported_pack_reviews_as_the_same_pack() {
    let dir = tempfile::tempdir().unwrap();
    let pack = dir.path().join("glazed");
    fs::create_dir_all(pack.join("textures")).unwrap();
    let manifest = "{\"header\": {\"name\": \"Glazed\", \"uuid\": \"u-glazed\", \"version\": [1, 2, 0]}, \"modules\": [{\"type\": \"resources\"}]}";
    fs::write(pack.join("manifest.json"), manifest).unwrap();
    fs::write(pack.join("textures").join("a.png"), vec![9u8; 100]).unwrap();
    let dest = dir.path().join("Glazed.mcpack");
    Exporter::new().export(&pack, &dest, &mut |_, _| {}, &|| false).unwrap();

    let items = reviewed(&dest, dir.path());

    assert!(
        matches!(&items[..], [ReviewItem::Pack { manifest, .. }] if manifest.uuid == "u-glazed" && manifest.name == "Glazed"),
        "{items:?}"
    );
}
