use crate::support::Junction;
use amml_launcher_core::{DataReader, PackKind, PackManifest, PackPlace};
use std::path::{Path, PathBuf};

const MOJANG: &str = "games/com.mojang";

fn manifest(uuid: &str, version: [u32; 3], name: &str, module: &str) -> String {
    format!(
        "{{\n  \"format_version\": 2,\n  \"header\": {{ \"name\": \"{name}\", \"uuid\": \"{uuid}\", \"version\": [{}, {}, {}] }},\n  \"modules\": [ {{ \"type\": \"{module}\", \"uuid\": \"m-{uuid}\", \"version\": [1, 0, 0] }} ]\n}}\n",
        version[0], version[1], version[2]
    )
}

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn pack(dir: &Path, uuid: &str, version: [u32; 3], name: &str, module: &str) {
    write(&dir.join("manifest.json"), &manifest(uuid, version, name, module));
}

// a level.dat with the 8-byte header and a little-endian NBT root holding one GameType int
fn level_dat(mode: i32) -> Vec<u8> {
    let mut body = vec![0x0a, 0x00, 0x00];
    body.extend_from_slice(&[0x03, 0x08, 0x00]);
    body.extend_from_slice(b"GameType");
    body.extend_from_slice(&mode.to_le_bytes());
    body.push(0x00);
    let mut bytes = 10u32.to_le_bytes().to_vec();
    bytes.extend_from_slice(&(body.len() as u32).to_le_bytes());
    bytes.extend_from_slice(&body);
    bytes
}

fn world(bedrock: &Path, user: &str, folder: &str, name: Option<&str>, uses: &[(&str, [u32; 3])]) -> PathBuf {
    let dir = bedrock.join("Users").join(user).join(MOJANG).join("minecraftWorlds").join(folder);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("level.dat"), level_dat(1)).unwrap();
    if let Some(name) = name {
        std::fs::write(dir.join("levelname.txt"), name).unwrap();
    }
    let list: Vec<String> = uses
        .iter()
        .map(|(uuid, v)| format!("{{\"pack_id\": \"{uuid}\", \"version\": [{}, {}, {}]}}", v[0], v[1], v[2]))
        .collect();
    std::fs::write(dir.join("world_resource_packs.json"), format!("[{}]", list.join(","))).unwrap();
    dir
}

fn shared(bedrock: &Path, folder: &str) -> PathBuf {
    bedrock.join("Users").join("Shared").join(MOJANG).join(folder)
}

#[test]
fn world_name_from_levelname_txt() {
    let temp = tempfile::tempdir().unwrap();
    world(temp.path(), "123", "AbCdEfGhIjK=", Some("Trident Killer"), &[]);
    let worlds = DataReader::new().worlds(temp.path());
    assert_eq!(worlds.len(), 1);
    assert_eq!(worlds[0].name, "Trident Killer");
    assert_eq!(worlds[0].id, "AbCdEfGhIjK=");
    assert_eq!(worlds[0].mode.as_deref(), Some("creative"));
    assert!(worlds[0].readable);
}

#[test]
fn world_name_falls_back_to_folder() {
    let temp = tempfile::tempdir().unwrap();
    world(temp.path(), "123", "NoName0000A=", None, &[]);
    let worlds = DataReader::new().worlds(temp.path());
    assert_eq!(worlds[0].name, "NoName0000A=");
}

#[test]
fn world_pack_missing_when_not_found() {
    let temp = tempfile::tempdir().unwrap();
    pack(&shared(temp.path(), "resource_packs").join("faithful"), "u-found", [1, 0, 0], "Faithful", "resources");
    world(temp.path(), "123", "W1", Some("One"), &[("u-found", [1, 0, 0]), ("u-gone", [2, 0, 0])]);
    let worlds = DataReader::new().worlds(temp.path());
    let refs = &worlds[0].packs;
    assert_eq!(refs.len(), 2);
    let found = refs.iter().find(|item| item.uuid == "u-found").unwrap();
    assert_eq!(found.place, Some(PackPlace::Global));
    assert_eq!(found.kind, PackKind::Resource);
    let gone = refs.iter().find(|item| item.uuid == "u-gone").unwrap();
    assert_eq!(gone.place, None);
}

#[test]
fn development_pack_is_not_missing() {
    let temp = tempfile::tempdir().unwrap();
    pack(&shared(temp.path(), "development_resource_packs").join("wip"), "u-dev", [0, 1, 0], "Wip", "resources");
    world(temp.path(), "123", "W1", Some("One"), &[("u-dev", [0, 1, 0])]);
    let worlds = DataReader::new().worlds(temp.path());
    assert_eq!(worlds[0].packs[0].place, Some(PackPlace::Development));
    let packs = DataReader::new().packs(temp.path());
    assert_eq!(packs.len(), 1);
    assert_eq!(packs[0].place, PackPlace::Development);
}

#[test]
fn unreadable_manifest_is_a_row_not_an_error() {
    let temp = tempfile::tempdir().unwrap();
    write(&shared(temp.path(), "behavior_packs").join("broken").join("manifest.json"), "{ not json");
    pack(&shared(temp.path(), "behavior_packs").join("fine"), "u-fine", [1, 2, 3], "Fine", "data");
    let packs = DataReader::new().packs(temp.path());
    assert_eq!(packs.len(), 2);
    let broken = packs.iter().find(|item| item.folder.ends_with("broken")).unwrap();
    assert!(broken.manifest.is_none());
    let fine = packs.iter().find(|item| item.folder.ends_with("fine")).unwrap();
    assert_eq!(fine.manifest.as_ref().unwrap().kind, PackKind::Behavior);
}

#[test]
fn manifest_with_comments_parses() {
    let text = "// made by a tool\n{\n  \"header\": { \"name\": \"Lit\", \"uuid\": \"u-lit\", \"version\": \"2.4.0\" },\n  // one module\n  \"modules\": [ { \"type\": \"script\" } ]\n}\n";
    let parsed = PackManifest::parse(text.as_bytes()).unwrap();
    assert_eq!(parsed.uuid, "u-lit");
    assert_eq!(parsed.version, [2, 4, 0]);
    assert_eq!(parsed.name, "Lit");
    assert_eq!(parsed.kind, PackKind::Behavior);
}

#[test]
fn used_by_counts_worlds() {
    let temp = tempfile::tempdir().unwrap();
    pack(&shared(temp.path(), "resource_packs").join("faithful"), "u-f", [1, 0, 0], "Faithful", "resources");
    world(temp.path(), "123", "W1", Some("One"), &[("u-f", [1, 0, 0])]);
    world(temp.path(), "123", "W2", Some("Two"), &[("u-f", [1, 0, 0])]);
    world(temp.path(), "123", "W3", Some("Three"), &[]);
    let packs = DataReader::new().packs(temp.path());
    let faithful = packs.iter().find(|item| item.place == PackPlace::Global).unwrap();
    assert_eq!(faithful.used_by, 2);
}

#[test]
fn pack_name_comes_from_its_language_file() {
    let temp = tempfile::tempdir().unwrap();
    let dir = shared(temp.path(), "resource_packs").join("glazed");
    pack(&dir, "u-glazed", [1, 0, 0], "pack.name", "resources");
    write(&dir.join("texts").join("en_US.lang"), "pack.name=Glazed Numbers\n");
    let packs = DataReader::new().packs(temp.path());
    assert_eq!(packs[0].manifest.as_ref().map(|manifest| manifest.name.as_str()), Some("Glazed Numbers"));
}

#[test]
fn a_pack_one_folder_down_is_read_and_an_empty_folder_is_not() {
    let temp = tempfile::tempdir().unwrap();
    let outer = shared(temp.path(), "behavior_packs").join("MoreCamera");
    pack(&outer.join("MoreCamPers"), "u-cam", [3, 2, 1], "More Camera", "data");
    std::fs::create_dir_all(shared(temp.path(), "behavior_packs").join("Speedomete")).unwrap();
    let packs = DataReader::new().packs(temp.path());
    let found: Vec<(PathBuf, Option<&str>)> = packs
        .iter()
        .map(|pack| (pack.folder.clone(), pack.manifest.as_ref().map(|manifest| manifest.name.as_str())))
        .collect();
    assert_eq!(
        found,
        vec![
            (outer.join("MoreCamPers"), Some("More Camera")),
            (shared(temp.path(), "behavior_packs").join("Speedomete"), None),
        ]
    );
}

#[test]
fn linked_pack_and_world_folders_are_listed_and_packs_marked_linked() {
    let temp = tempfile::tempdir().unwrap();
    let elsewhere = temp.path().join("elsewhere");
    pack(&elsewhere.join("repo_pack"), "u-repo", [1, 0, 0], "Repo Pack", "resources");
    pack(&elsewhere.join("outer").join("inner"), "u-inner", [1, 0, 0], "Inner Pack", "data");
    let linked_world = world(temp.path(), "elsewhere-user", "Linked=", Some("Linked World"), &[]);
    pack(&shared(temp.path(), "resource_packs").join("plain"), "u-plain", [1, 0, 0], "Plain", "resources");
    Junction::make(&shared(temp.path(), "resource_packs").join("RepoLink"), &elsewhere.join("repo_pack"));
    Junction::make(&shared(temp.path(), "behavior_packs").join("OuterLink"), &elsewhere.join("outer"));
    let worlds_dir = temp.path().join("Users").join("123").join(MOJANG).join("minecraftWorlds");
    Junction::make(&worlds_dir.join("LinkedW="), &linked_world);

    let reader = DataReader::new();
    let packs = reader.packs(temp.path());
    let found: Vec<(&str, bool)> = packs
        .iter()
        .map(|pack| (pack.manifest.as_ref().map(|manifest| manifest.name.as_str()).unwrap_or("?"), pack.linked))
        .collect();
    assert_eq!(found, vec![("Repo Pack", true), ("Plain", false), ("Inner Pack", true)]);
    let names: Vec<String> = reader.worlds(temp.path()).into_iter().map(|world| world.id).collect();
    assert!(names.contains(&"LinkedW=".to_string()), "worlds {names:?}");
}
