use crate::support::{FixedSpace, Junction, Zips};
use amml_launcher_core::{
    DataReader, DataTarget, ImportReviewer, PackKind, ReviewItem, ReviewStatus, ZipGuard, ZipLimits,
};
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use zip::ZipArchive;

const GIB: u64 = 1024 * 1024 * 1024;

fn reviewer(free: u64) -> ImportReviewer {
    ImportReviewer::new(DataReader::new(), Arc::new(FixedSpace::new(free)))
}

fn target(root: &Path) -> DataTarget {
    DataTarget { id: "shared".to_string(), folder: root.join("data"), shared: true, instances: vec!["a".to_string()] }
}

fn manifest(uuid: &str, version: [u32; 3], name: &str, module: &str) -> String {
    format!(
        "{{\"header\": {{\"name\": \"{name}\", \"uuid\": \"{uuid}\", \"version\": [{}, {}, {}]}}, \"modules\": [{{\"type\": \"{module}\"}}]}}",
        version[0], version[1], version[2]
    )
}

fn mojang(target: &DataTarget, user: &str) -> PathBuf {
    target.bedrock().join("Users").join(user).join("games").join("com.mojang")
}

fn installed_pack(target: &DataTarget, folder: &str, uuid: &str, version: [u32; 3]) {
    let dir = mojang(target, "Shared").join(folder).join(uuid);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("manifest.json"), manifest(uuid, version, "Old", "resources")).unwrap();
}

fn installed_world(target: &DataTarget, folder: &str, name: &str, uses: &[(&str, [u32; 3])]) {
    let dir = mojang(target, "123").join("minecraftWorlds").join(folder);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("level.dat"), b"12345678").unwrap();
    std::fs::write(dir.join("levelname.txt"), name).unwrap();
    let list: Vec<String> = uses
        .iter()
        .map(|(uuid, v)| format!("{{\"pack_id\": \"{uuid}\", \"version\": [{}, {}, {}]}}", v[0], v[1], v[2]))
        .collect();
    std::fs::write(dir.join("world_resource_packs.json"), format!("[{}]", list.join(","))).unwrap();
}

fn packs(items: &[ReviewItem]) -> Vec<(&str, &ReviewStatus, PackKind)> {
    items
        .iter()
        .filter_map(|item| match item {
            ReviewItem::Pack { manifest, status, .. } => Some((manifest.uuid.as_str(), status, manifest.kind)),
            ReviewItem::World { .. } => None,
        })
        .collect()
}

#[test]
fn mcpack_root_manifest_is_new() {
    let temp = tempfile::tempdir().unwrap();
    let text = manifest("u-new", [1, 0, 0], "New", "resources");
    let file =
        Zips::raw(&temp.path().join("new.mcpack"), &[("manifest.json", text.as_bytes()), ("pack_icon.png", b"png")]);
    let review = reviewer(100 * GIB).review(&[file], &target(temp.path()));
    let found = packs(&review.files[0].items);
    assert_eq!(found, vec![("u-new", &ReviewStatus::New, PackKind::Resource)]);
    assert_eq!(review.writes(), (1, 0));
}

#[test]
fn pack_in_top_folder_imports() {
    let temp = tempfile::tempdir().unwrap();
    let text = manifest("u-top", [1, 0, 0], "Top", "data");
    let file = Zips::raw(&temp.path().join("top.mcpack"), &[("Top Pack/manifest.json", text.as_bytes())]);
    let review = reviewer(100 * GIB).review(&[file], &target(temp.path()));
    assert!(review.files[0].refused.is_none());
    assert_eq!(packs(&review.files[0].items), vec![("u-top", &ReviewStatus::New, PackKind::Behavior)]);
}

#[test]
fn addon_with_nested_and_folder_packs() {
    let temp = tempfile::tempdir().unwrap();
    let inner_text = manifest("u-inner", [1, 0, 0], "Inner", "resources");
    let inner = Zips::raw(&temp.path().join("inner.mcpack"), &[("manifest.json", inner_text.as_bytes())]);
    let inner_bytes = std::fs::read(inner).unwrap();
    let folder_text = manifest("u-folder", [1, 0, 0], "Folder", "data");
    let file = Zips::raw(
        &temp.path().join("both.mcaddon"),
        &[("inner.mcpack", inner_bytes.as_slice()), ("Folder BP/manifest.json", folder_text.as_bytes())],
    );
    let review = reviewer(100 * GIB).review(&[file], &target(temp.path()));
    let mut uuids: Vec<&str> = packs(&review.files[0].items).into_iter().map(|(uuid, _, _)| uuid).collect();
    uuids.sort();
    assert_eq!(uuids, vec!["u-folder", "u-inner"]);
}

#[test]
fn same_uuid_lower_version_replaces_and_lists_worlds() {
    let temp = tempfile::tempdir().unwrap();
    let target = target(temp.path());
    installed_pack(&target, "resource_packs", "u-tools", [2, 3, 1]);
    installed_world(&target, "W1", "Trident Killer", &[("u-tools", [2, 3, 1])]);
    installed_world(&target, "W2", "Skyblock", &[("u-tools", [2, 3, 1])]);
    installed_world(&target, "W3", "Other", &[]);
    let text = manifest("u-tools", [2, 4, 0], "Tools", "resources");
    let file = Zips::raw(&temp.path().join("tools.mcpack"), &[("manifest.json", text.as_bytes())]);
    let review = reviewer(100 * GIB).review(&[file], &target);
    let found = packs(&review.files[0].items);
    let ReviewStatus::Replaces { old, worlds } = found[0].1 else { panic!("expected replaces, got {:?}", found[0].1) };
    assert_eq!(*old, [2, 3, 1]);
    let mut names = worlds.clone();
    names.sort();
    assert_eq!(names, vec!["Skyblock".to_string(), "Trident Killer".to_string()]);
    assert_eq!(review.writes(), (1, 0));
}

#[test]
fn same_uuid_higher_version_already_there() {
    let temp = tempfile::tempdir().unwrap();
    let target = target(temp.path());
    installed_pack(&target, "resource_packs", "u-tools", [3, 0, 0]);
    let text = manifest("u-tools", [2, 4, 0], "Tools", "resources");
    let file = Zips::raw(&temp.path().join("tools.mcpack"), &[("manifest.json", text.as_bytes())]);
    let review = reviewer(100 * GIB).review(&[file], &target);
    assert_eq!(packs(&review.files[0].items)[0].1, &ReviewStatus::AlreadyThere);
    assert_eq!(review.writes(), (0, 0));
}

#[test]
fn development_uuid_skipped() {
    let temp = tempfile::tempdir().unwrap();
    let target = target(temp.path());
    installed_pack(&target, "development_resource_packs", "u-wip", [0, 1, 0]);
    let text = manifest("u-wip", [9, 0, 0], "Wip", "resources");
    let file = Zips::raw(&temp.path().join("wip.mcpack"), &[("manifest.json", text.as_bytes())]);
    let review = reviewer(100 * GIB).review(&[file], &target);
    assert_eq!(packs(&review.files[0].items)[0].1, &ReviewStatus::AlreadyThereDevelopment);
    assert_eq!(review.writes(), (0, 0));
}

#[test]
fn mcworld_is_new_world_and_inner_packs_stay() {
    let temp = tempfile::tempdir().unwrap();
    let text = manifest("u-rules", [3, 1, 0], "Rules", "data");
    let file = Zips::raw(
        &temp.path().join("sky.mcworld"),
        &[
            ("level.dat", b"12345678"),
            ("levelname.txt", b"Skyblock Classic"),
            ("behavior_packs/rules/manifest.json", text.as_bytes()),
        ],
    );
    let review = reviewer(100 * GIB).review(&[file], &target(temp.path()));
    let items = &review.files[0].items;
    let world = items.iter().find_map(|item| match item {
        ReviewItem::World { name, name_taken, .. } => Some((name.clone(), *name_taken)),
        ReviewItem::Pack { .. } => None,
    });
    assert_eq!(world, Some(("Skyblock Classic".to_string(), false)));
    assert_eq!(packs(items), vec![("u-rules", &ReviewStatus::StaysInWorld, PackKind::Behavior)]);
    assert_eq!(review.writes(), (0, 1));
}

#[test]
fn same_world_name_is_name_taken() {
    let temp = tempfile::tempdir().unwrap();
    let target = target(temp.path());
    installed_world(&target, "W1", "Skyblock Classic", &[]);
    let file = Zips::raw(
        &temp.path().join("sky.mcworld"),
        &[("level.dat", b"12345678"), ("levelname.txt", b"Skyblock Classic")],
    );
    let review = reviewer(100 * GIB).review(&[file], &target);
    let taken = review.files[0].items.iter().any(|item| matches!(item, ReviewItem::World { name_taken: true, .. }));
    assert!(taken);
}

#[test]
fn not_a_zip_refused() {
    let temp = tempfile::tempdir().unwrap();
    let file = temp.path().join("plain.mcpack");
    std::fs::write(&file, b"not a zip").unwrap();
    let review = reviewer(100 * GIB).review(&[file], &target(temp.path()));
    assert!(review.files[0].refused.as_deref().unwrap().starts_with("Not a valid .mcpack"));
}

#[test]
fn mcpack_without_manifest_refused() {
    let temp = tempfile::tempdir().unwrap();
    let file = Zips::raw(&temp.path().join("water.mcpack"), &[("textures/water.png", b"png")]);
    let review = reviewer(100 * GIB).review(&[file], &target(temp.path()));
    assert_eq!(review.files[0].refused.as_deref(), Some("Not a valid .mcpack: there is no manifest.json in it."));
}

#[test]
fn mcworld_without_level_dat_refused() {
    let temp = tempfile::tempdir().unwrap();
    let file = Zips::raw(&temp.path().join("empty.mcworld"), &[("levelname.txt", b"Empty")]);
    let review = reviewer(100 * GIB).review(&[file], &target(temp.path()));
    assert_eq!(review.files[0].refused.as_deref(), Some("Not a valid .mcworld: there is no level.dat in it."));
}

#[test]
fn entry_with_dotdot_refused() {
    let temp = tempfile::tempdir().unwrap();
    let text = manifest("u-evil", [1, 0, 0], "Evil", "resources");
    let file =
        Zips::raw(&temp.path().join("evil.mcpack"), &[("manifest.json", text.as_bytes()), ("../../escape.txt", b"x")]);
    let review = reviewer(100 * GIB).review(&[file], &target(temp.path()));
    assert!(review.files[0].refused.is_some());
    assert_eq!(review.writes(), (0, 0));
}

#[test]
fn one_bad_file_does_not_refuse_others() {
    let temp = tempfile::tempdir().unwrap();
    let bad = temp.path().join("bad.mcpack");
    std::fs::write(&bad, b"nope").unwrap();
    let text = manifest("u-good", [1, 0, 0], "Good", "resources");
    let good = Zips::raw(&temp.path().join("good.mcpack"), &[("manifest.json", text.as_bytes())]);
    let review = reviewer(100 * GIB).review(&[bad, good], &target(temp.path()));
    assert!(review.files[0].refused.is_some());
    assert!(review.files[1].refused.is_none());
    assert_eq!(review.writes(), (1, 0));
}

// A world zip whose `db/big.ldb` entry says it unpacks to 3 GiB: the stored entry is empty, and the size field of
// its central directory record is raised after the zip is written.
fn big_world(path: &Path) -> PathBuf {
    let file = Zips::raw(path, &[("level.dat", b"12345678"), ("levelname.txt", b"Big"), ("db/big.ldb", b"")]);
    let mut bytes = std::fs::read(&file).unwrap();
    let name = b"db/big.ldb";
    let mut at = 0;
    while at + 46 < bytes.len() {
        if bytes[at..at + 4] == [0x50, 0x4b, 0x01, 0x02] && bytes[at + 46..].starts_with(name) {
            bytes[at + 24..at + 28].copy_from_slice(&(3 * GIB as u32).to_le_bytes());
        }
        at += 1;
    }
    std::fs::write(&file, bytes).unwrap();
    file
}

#[test]
fn large_world_size_from_central_directory() {
    let temp = tempfile::tempdir().unwrap();
    let file = big_world(&temp.path().join("big.mcworld"));
    let review = reviewer(100 * GIB).review(&[file], &target(temp.path()));
    assert!(review.files[0].refused.is_none(), "{:?}", review.files[0].refused);
    let bytes = review.files[0].items.iter().find_map(|item| match item {
        ReviewItem::World { bytes, .. } => Some(*bytes),
        ReviewItem::Pack { .. } => None,
    });
    assert!(bytes.unwrap() >= 3 * GIB);
    assert!(review.bytes() >= 3 * GIB);
}

#[test]
fn world_larger_than_free_space_refused() {
    let temp = tempfile::tempdir().unwrap();
    let file = big_world(&temp.path().join("big.mcworld"));
    let review = reviewer(4 * GIB).review(&[file], &target(temp.path()));
    assert!(review.files[0].refused.as_deref().unwrap().contains("free space"));
}

#[test]
fn mod_limits_unchanged() {
    let temp = tempfile::tempdir().unwrap();
    assert_eq!(ZipLimits::MOD, ZipLimits { max_entries: 20_000, max_unpacked: 512 * 1024 * 1024 });
    let file = big_world(&temp.path().join("big.zip"));
    let mut archive = ZipArchive::new(File::open(file).unwrap()).unwrap();
    assert!(ZipGuard::entries(&mut archive, &ZipLimits::MOD).is_err());
}

#[test]
fn pack_names_come_from_their_language_files() {
    let temp = tempfile::tempdir().unwrap();
    let top = manifest("u-top", [1, 0, 0], "pack.name", "resources");
    let inner = manifest("u-inner", [1, 0, 0], "pack.name", "data");
    let file = Zips::raw(
        &temp.path().join("both.mcaddon"),
        &[
            ("Glazed/manifest.json", top.as_bytes()),
            ("Glazed/texts/en_US.lang", b"pack.name=Glazed Numbers"),
            ("Other/manifest.json", inner.as_bytes()),
        ],
    );
    let review = reviewer(100 * GIB).review(&[file], &target(temp.path()));
    let names: Vec<&str> = review.files[0]
        .items
        .iter()
        .filter_map(|item| match item {
            ReviewItem::Pack { manifest, .. } => Some(manifest.name.as_str()),
            ReviewItem::World { .. } => None,
        })
        .collect();
    assert_eq!(names, vec!["Glazed Numbers", "pack.name"]);
}

#[test]
fn a_linked_global_copy_is_never_replaced() {
    let temp = tempfile::tempdir().unwrap();
    let target = target(temp.path());
    let source = temp.path().join("repo").join("pack");
    std::fs::create_dir_all(&source).unwrap();
    std::fs::write(source.join("manifest.json"), manifest("u-repo", [1, 0, 0], "Repo", "resources")).unwrap();
    Junction::make(&mojang(&target, "Shared").join("resource_packs").join("RepoLink"), &source);
    let text = manifest("u-repo", [2, 0, 0], "Repo", "resources");
    let file = Zips::raw(&temp.path().join("repo.mcpack"), &[("manifest.json", text.as_bytes())]);
    let review = reviewer(100 * GIB).review(&[file], &target);
    assert_eq!(packs(&review.files[0].items)[0].1, &ReviewStatus::AlreadyThereDevelopment);
    assert_eq!(review.writes(), (0, 0));
}
