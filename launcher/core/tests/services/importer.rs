use crate::support::{FakeProcesses, FixedSpace, Roots, Zips};
use amml_launcher_core::{
    DataReader, DataTarget, ImportReview, ImportReviewer, ImportTab, Importer, InstanceGuard, LauncherError,
};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

const GIB: u64 = 1024 * 1024 * 1024;

struct Setup {
    _temp: tempfile::TempDir,
    root: PathBuf,
    processes: FakeProcesses,
    space: FixedSpace,
    target: DataTarget,
}

impl Setup {
    fn new() -> Setup {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().to_path_buf();
        let target = DataTarget {
            id: "shared".to_string(),
            folder: root.join("data"),
            shared: true,
            instances: vec!["one".to_string()],
        };
        Setup { _temp: temp, root, processes: FakeProcesses::new(), space: FixedSpace::new(100 * GIB), target }
    }

    fn review(&self, files: &[PathBuf]) -> ImportReview {
        ImportReviewer::new(DataReader::new(), Arc::new(self.space.clone())).review(files, &self.target)
    }

    fn importer(&self) -> Importer<FakeProcesses> {
        Importer::new(
            InstanceGuard::new(Arc::new(self.processes.clone())),
            Roots::paths(&self.root),
            Arc::new(self.space.clone()),
        )
    }

    fn apply(&self, review: &ImportReview) -> Result<amml_launcher_core::ImportOutcome, LauncherError> {
        self.importer().apply(review, &mut |_, _| {}, &|| false)
    }

    fn mojang(&self, user: &str) -> PathBuf {
        self.target.bedrock().join("Users").join(user).join("games").join("com.mojang")
    }

    fn pack_file(&self, file: &str, uuid: &str, version: [u32; 3], name: &str, size: usize) -> PathBuf {
        let text = manifest(uuid, version, name);
        let filler = vec![b'x'; size];
        Zips::raw(&self.root.join(file), &[("manifest.json", text.as_bytes()), ("textures/a.png", filler.as_slice())])
    }

    fn installed_pack(&self, folder: &str, uuid: &str, version: [u32; 3]) -> PathBuf {
        let dir = self.mojang("Shared").join("resource_packs").join(folder);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("manifest.json"), manifest(uuid, version, "Old")).unwrap();
        dir
    }

    fn world_file(&self, file: &str, name: &str) -> PathBuf {
        Zips::raw(&self.root.join(file), &[("level.dat", b"12345678"), ("levelname.txt", name.as_bytes())])
    }

    fn installed_world(&self, user: &str, folder: &str) {
        let dir = self.mojang(user).join("minecraftWorlds").join(folder);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("level.dat"), b"12345678").unwrap();
    }

    // every folder below the target that a failed or finished import must not leave behind
    fn leftovers(&self) -> Vec<PathBuf> {
        let mut found = Vec::new();
        Self::walk(&self.target.bedrock(), &mut found);
        found
    }

    fn walk(dir: &Path, found: &mut Vec<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with(".amml-") || name.contains(".amml-old-") {
                found.push(entry.path());
            }
            if entry.path().is_dir() {
                Self::walk(&entry.path(), found);
            }
        }
    }
}

fn manifest(uuid: &str, version: [u32; 3], name: &str) -> String {
    format!(
        "{{\"header\": {{\"name\": \"{name}\", \"uuid\": \"{uuid}\", \"version\": [{}, {}, {}]}}, \"modules\": [{{\"type\": \"resources\"}}]}}",
        version[0], version[1], version[2]
    )
}

fn children(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .map(|entries| entries.flatten().map(|entry| entry.file_name().to_string_lossy().to_string()).collect())
        .unwrap_or_default();
    names.sort();
    names
}

#[test]
fn writes_new_pack_into_global_folder() {
    let setup = Setup::new();
    let file = setup.pack_file("tools.mcpack", "u-tools", [1, 0, 0], "Better Tools", 10);
    let outcome = setup.apply(&setup.review(&[file])).unwrap();
    assert_eq!((outcome.packs, outcome.worlds), (1, 0));
    assert_eq!(outcome.last, Some(ImportTab::Packs));
    let folder = setup.mojang("Shared").join("resource_packs").join("Better Tools");
    assert!(folder.join("manifest.json").is_file());
    assert!(folder.join("textures").join("a.png").is_file());
    assert!(setup.leftovers().is_empty());
}

#[test]
fn replace_keeps_old_until_new_complete() {
    let setup = Setup::new();
    let old = setup.installed_pack("tools", "u-tools", [1, 0, 0]);
    let file = setup.pack_file("tools.mcpack", "u-tools", [2, 0, 0], "Tools", 512 * 1024);
    let review = setup.review(&[file]);
    let cancel = AtomicBool::new(false);
    let result = setup
        .importer()
        .apply(&review, &mut |_, _| cancel.store(true, Ordering::SeqCst), &|| cancel.load(Ordering::SeqCst));
    assert!(matches!(result, Err(LauncherError::Gdk(amml_gdk::GdkError::Cancelled))), "{result:?}");
    let kept = std::fs::read_to_string(old.join("manifest.json")).unwrap();
    assert!(kept.contains("[1, 0, 0]"));
    assert!(setup.leftovers().is_empty(), "{:?}", setup.leftovers());

    let review = setup.review(&[setup.root.join("tools.mcpack")]);
    setup.apply(&review).unwrap();
    let replaced = std::fs::read_to_string(old.join("manifest.json")).unwrap();
    assert!(replaced.contains("[2, 0, 0]"));
    assert!(setup.leftovers().is_empty());
}

#[test]
fn cancel_mid_world_leaves_nothing() {
    let setup = Setup::new();
    let filler = vec![b'w'; 1024 * 1024];
    let file = Zips::raw(
        &setup.root.join("big.mcworld"),
        &[("level.dat", b"12345678"), ("levelname.txt", b"Big"), ("db/000001.ldb", filler.as_slice())],
    );
    let review = setup.review(&[file]);
    let cancel = AtomicBool::new(false);
    let result = setup
        .importer()
        .apply(&review, &mut |_, _| cancel.store(true, Ordering::SeqCst), &|| cancel.load(Ordering::SeqCst));
    assert!(matches!(result, Err(LauncherError::Gdk(amml_gdk::GdkError::Cancelled))));
    assert!(setup.leftovers().is_empty());
    let worlds = setup.mojang("Shared").join("minecraftWorlds");
    assert!(children(&worlds).is_empty());
}

#[test]
fn free_space_checked_again_at_write() {
    let setup = Setup::new();
    let file = setup.pack_file("tools.mcpack", "u-tools", [1, 0, 0], "Tools", 10);
    let review = setup.review(&[file]);
    setup.space.set(GIB);
    let result = setup.apply(&review);
    assert!(matches!(result, Err(LauncherError::NoSpace { .. })), "{result:?}");
    assert!(children(&setup.mojang("Shared").join("resource_packs")).is_empty());
}

#[test]
fn world_gets_new_twelve_char_folder() {
    let setup = Setup::new();
    let file = setup.world_file("sky.mcworld", "Skyblock");
    let outcome = setup.apply(&setup.review(&[file])).unwrap();
    assert_eq!(outcome.last, Some(ImportTab::Worlds));
    let names = children(&setup.mojang("Shared").join("minecraftWorlds"));
    assert_eq!(names.len(), 1);
    assert_eq!(names[0].len(), 12);
    assert!(names[0].chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '='));
}

#[test]
fn world_goes_to_most_recent_user_folder() {
    let setup = Setup::new();
    // the newer world is in the folder that sorts first, so folder order cannot pass this test
    setup.installed_world("222", "Old");
    std::thread::sleep(std::time::Duration::from_millis(50));
    setup.installed_world("111", "New");
    let file = setup.world_file("sky.mcworld", "Skyblock");
    setup.apply(&setup.review(&[file])).unwrap();
    assert_eq!(children(&setup.mojang("111").join("minecraftWorlds")).len(), 2);
    assert_eq!(children(&setup.mojang("222").join("minecraftWorlds")).len(), 1);
}

#[test]
fn world_goes_to_shared_when_no_user_folder() {
    let setup = Setup::new();
    let file = setup.world_file("sky.mcworld", "Skyblock");
    setup.apply(&setup.review(&[file])).unwrap();
    assert_eq!(children(&setup.mojang("Shared").join("minecraftWorlds")).len(), 1);
}

#[test]
fn pack_folder_name_is_windows_safe() {
    let setup = Setup::new();
    let file = setup.pack_file("con.mcpack", "u-con", [1, 0, 0], "CON", 1);
    let other = setup.pack_file("odd.mcpack", "u-odd", [1, 0, 0], "a:b*c?. ", 1);
    setup.apply(&setup.review(&[file, other])).unwrap();
    let names = children(&setup.mojang("Shared").join("resource_packs"));
    assert_eq!(names, vec!["_CON".to_string(), "a_b_c_".to_string()]);
}

#[test]
fn name_clash_with_other_pack_adds_number() {
    let setup = Setup::new();
    setup.installed_pack("Tools", "u-someone-else", [1, 0, 0]);
    let file = setup.pack_file("tools.mcpack", "u-tools", [1, 0, 0], "Tools", 1);
    setup.apply(&setup.review(&[file])).unwrap();
    let names = children(&setup.mojang("Shared").join("resource_packs"));
    assert_eq!(names, vec!["Tools".to_string(), "Tools (2)".to_string()]);
}

#[test]
fn refuses_when_game_starts_after_review() {
    let setup = Setup::new();
    let file = setup.pack_file("tools.mcpack", "u-tools", [1, 0, 0], "Tools", 1);
    let review = setup.review(&[file]);
    let exe = setup.root.join("instances").join("one").join("Minecraft.Windows.exe");
    setup.processes.start(7, exe);
    match setup.apply(&review) {
        Err(LauncherError::InstanceRunning(name)) => assert_eq!(name, "one"),
        other => panic!("{other:?}"),
    }
    assert!(children(&setup.mojang("Shared").join("resource_packs")).is_empty());
}

#[test]
fn skipped_rows_write_nothing() {
    let setup = Setup::new();
    let old = setup.installed_pack("tools", "u-tools", [3, 0, 0]);
    let file = setup.pack_file("tools.mcpack", "u-tools", [2, 0, 0], "Tools", 1);
    let outcome = setup.apply(&setup.review(&[file])).unwrap();
    assert_eq!((outcome.packs, outcome.worlds), (0, 0));
    assert_eq!(outcome.last, None);
    assert!(std::fs::read_to_string(old.join("manifest.json")).unwrap().contains("[3, 0, 0]"));
    assert_eq!(children(&setup.mojang("Shared").join("resource_packs")), vec!["tools".to_string()]);
}

#[test]
fn replace_failure_after_staging_keeps_old() {
    let setup = Setup::new();
    let old = setup.installed_pack("tools", "u-tools", [1, 0, 0]);
    // an open file inside the old pack makes Windows refuse to move it aside, after staging is done
    let held = std::fs::File::open(old.join("manifest.json")).unwrap();
    let file = setup.pack_file("tools.mcpack", "u-tools", [2, 0, 0], "Tools", 10);

    let result = setup.apply(&setup.review(&[file]));
    drop(held);

    assert!(result.is_err(), "{result:?}");
    assert!(std::fs::read_to_string(old.join("manifest.json")).unwrap().contains("[1, 0, 0]"));
    assert!(setup.leftovers().is_empty(), "{:?}", setup.leftovers());
}

#[test]
fn old_staging_folders_are_swept() {
    let setup = Setup::new();
    let stale = setup.target.bedrock().join(".amml-import-0000");
    std::fs::create_dir_all(stale.join("half")).unwrap();
    let file = setup.pack_file("tools.mcpack", "u-tools", [1, 0, 0], "Tools", 10);
    setup.apply(&setup.review(&[file])).unwrap();
    assert!(!stale.exists());
}

#[test]
fn only_numeric_user_folders_take_worlds() {
    let setup = Setup::new();
    setup.installed_world("NotAUser", "Odd");
    let file = setup.world_file("sky.mcworld", "Skyblock");
    setup.apply(&setup.review(&[file])).unwrap();
    assert_eq!(children(&setup.mojang("Shared").join("minecraftWorlds")).len(), 1);
    assert_eq!(children(&setup.mojang("NotAUser").join("minecraftWorlds")).len(), 1);
}

#[test]
fn cancel_during_second_item_writes_nothing() {
    let setup = Setup::new();
    let old = setup.installed_pack("tools", "u-tools", [1, 0, 0]);
    let first = setup.pack_file("tools.mcpack", "u-tools", [2, 0, 0], "Tools", 10);
    let second = setup.pack_file("big.mcpack", "u-big", [1, 0, 0], "Big", 512 * 1024);
    let review = setup.review(&[first, second]);
    let cancel = AtomicBool::new(false);

    let result = setup.importer().apply(
        &review,
        &mut |done, _| {
            if done > 100_000 {
                cancel.store(true, Ordering::SeqCst);
            }
        },
        &|| cancel.load(Ordering::SeqCst),
    );

    assert!(matches!(result, Err(LauncherError::Gdk(amml_gdk::GdkError::Cancelled))), "{result:?}");
    assert_eq!(children(&setup.mojang("Shared").join("resource_packs")), vec!["tools".to_string()]);
    assert!(std::fs::read_to_string(old.join("manifest.json")).unwrap().contains("[1, 0, 0]"));
    assert!(setup.leftovers().is_empty(), "{:?}", setup.leftovers());
}

#[test]
fn replaced_pack_is_moved_aside_outside_the_pack_folders() {
    let setup = Setup::new();
    let old = setup.installed_pack("tools", "u-tools", [1, 0, 0]);
    let stale = setup.target.bedrock().join(".amml-old-stale");
    std::fs::create_dir_all(&stale).unwrap();
    let file = setup.pack_file("tools.mcpack", "u-tools", [2, 0, 0], "Tools", 10);

    setup.apply(&setup.review(&[file])).unwrap();

    assert!(std::fs::read_to_string(old.join("manifest.json")).unwrap().contains("[2, 0, 0]"));
    assert_eq!(children(&setup.mojang("Shared").join("resource_packs")), vec!["tools".to_string()]);
    assert!(!stale.exists());
}

#[test]
fn an_aside_folder_marked_as_the_only_copy_is_kept() {
    let setup = Setup::new();
    let kept = setup.target.bedrock().join(".amml-old-onlycopy");
    std::fs::create_dir_all(&kept).unwrap();
    std::fs::write(kept.join(".amml-restore"), b"C:\\old\\tools").unwrap();
    let file = setup.pack_file("tools.mcpack", "u-tools", [1, 0, 0], "Tools", 10);

    setup.apply(&setup.review(&[file])).unwrap();

    assert!(kept.exists());
}
