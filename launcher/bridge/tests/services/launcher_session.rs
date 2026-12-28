use crate::support::{RecordingHost, RecordingSink, Samples, StallingHost};
use amml_gdk::{CancelFlag, GdkError, InstallJournal, JournalStore};
use amml_launcher_bridge::{
    BridgeError, CatalogSortView, FaultKindView, InstallSteps, JobError, JobKind, JobStateView, LauncherSession,
    NotCopiedReasonView, RegistryStatusView,
};
use amml_launcher_core::{CoreServices, LauncherError, RegistryRef, SettingsStore};
use std::path::Path;
use std::sync::mpsc;
use std::time::Duration;

// how long a test waits for a reader to reach its host
const READER_START_LIMIT: Duration = Duration::from_secs(5);

fn session(root: &Path) -> LauncherSession<RecordingSink> {
    let cancel = CancelFlag::new();
    let services = CoreServices::new(Samples::paths(root), None, cancel.clone());
    LauncherSession::new(services, RecordingSink::new(), cancel)
}

fn downloads(root: &Path) -> std::path::PathBuf {
    let dir = Samples::paths(root).gdk().downloads();
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

// starts a job that runs until the returned sender is used
fn blocking_job(session: &LauncherSession<RecordingSink>) -> mpsc::Sender<()> {
    let (release, gate) = mpsc::channel::<()>();
    session
        .runner()
        .start(JobKind::UpdateAmml { name: "play".to_string() }, InstallSteps::for_amml(), move |_| {
            let _ = gate.recv_timeout(Duration::from_secs(20));
            Ok(())
        })
        .unwrap();
    release
}

#[test]
fn a_second_action_while_a_job_runs_is_refused_with_busy_and_changes_nothing_on_disk() {
    let dir = tempfile::tempdir().unwrap();
    let session = session(dir.path());
    let downloads = downloads(dir.path());
    std::fs::write(downloads.join("a.zip"), b"zip").unwrap();
    std::fs::write(downloads.join("b.zip.part"), b"part").unwrap();
    let settings_before = std::fs::read_to_string(Samples::paths(dir.path()).settings()).ok();
    let release = blocking_job(&session);

    let results = [
        session.set_mod_enabled("play", "@a/b", false).err(),
        session.remove_mod("play", "@a/b").err(),
        session.delete("play", "play").err(),
        session.mods("play").err(),
        session.catalog_search("play", "x").err(),
        session.catalog_sorted("play", "r", CatalogSortView::Size).err(),
        session.inspect_url("play", "https://x/a.zip").err(),
        session.launch("play").err(),
        session.download_remove("a.zip").err(),
        session.downloads_remove_unfinished().err(),
        session.remove_version("1.26.60.5").err(),
        session.set_preview(true).err(),
        session.set_early_amml(true).err(),
        session.add_registry("https://example.org/").err(),
        session.remove_registry("https://example.org/").err(),
    ];

    for (index, error) in results.iter().enumerate() {
        assert!(matches!(error, Some(BridgeError::Busy)), "call {index}: {error:?}");
    }
    assert!(downloads.join("a.zip").is_file());
    assert!(downloads.join("b.zip.part").is_file());
    assert_eq!(std::fs::read_to_string(Samples::paths(dir.path()).settings()).ok(), settings_before);
    release.send(()).unwrap();
    session.runner().wait();
}

#[test]
fn early_amml_is_read_from_the_next_refresh() {
    let dir = tempfile::tempdir().unwrap();
    let host = RecordingHost::start();
    let cancel = CancelFlag::new();
    let services = CoreServices::new(Samples::paths(dir.path()), Some(host.url()), cancel.clone());
    let session = LauncherSession::new(services, RecordingSink::new(), cancel);

    // a value that does not change writes nothing
    session.set_early_amml(false).unwrap();
    assert!(!Samples::paths(dir.path()).settings().exists());

    // the manager is built here, before the switch
    let _ = session.new_instance_mods("1.26.60.5");
    assert!(host.take_paths().contains(&"/registry.json".to_string()));

    for (on, wanted) in [(true, "/preview/registry.json"), (false, "/registry.json")] {
        session.set_early_amml(on).unwrap();
        assert_eq!(session.settings().unwrap().early_amml, on);

        session.refresh_registries().unwrap();
        assert_eq!(host.take_paths(), vec![wanted.to_string()], "refresh, on: {on}");

        let _ = session.new_instance_mods("1.26.60.5");
        assert_eq!(host.take_paths(), vec![wanted.to_string()], "manager read, on: {on}");
    }
}

#[test]
fn a_registry_refresh_runs_while_a_job_runs() {
    let dir = tempfile::tempdir().unwrap();
    let session = offline_session(dir.path());
    let release = blocking_job(&session);

    let refreshed = session.refresh_registries();

    assert!(refreshed.is_ok(), "{refreshed:?}");
    release.send(()).unwrap();
    session.runner().wait();
}

#[test]
fn a_refresh_with_no_network_sends_offline_views() {
    let dir = tempfile::tempdir().unwrap();
    let sink = RecordingSink::new();
    let cancel = CancelFlag::new();
    let services =
        CoreServices::new(Samples::paths(dir.path()), Some("https://127.0.0.1:1/".to_string()), cancel.clone());
    let session = LauncherSession::new(services, sink.clone(), cancel);

    let views = session.refresh_registries().unwrap();

    assert!(!views.is_empty());
    assert!(views.iter().all(|view| view.fetched.is_none() && view.status != RegistryStatusView::Ok), "{views:?}");
    assert_eq!(sink.registry_events(), vec![views.clone()]);
    assert_eq!(session.registry_views(), views);
}

#[test]
fn a_second_job_while_one_runs_is_refused_by_the_session() {
    let dir = tempfile::tempdir().unwrap();
    let session = session(dir.path());
    let release = blocking_job(&session);

    let refused = session.install_game_input();

    assert!(matches!(refused, Err(BridgeError::Busy)));
    release.send(()).unwrap();
    session.runner().wait();
}

#[test]
fn downloads_may_be_removed_once_no_job_runs() {
    let dir = tempfile::tempdir().unwrap();
    let session = session(dir.path());
    let downloads = downloads(dir.path());
    std::fs::write(downloads.join("a.zip"), b"zip").unwrap();
    std::fs::write(downloads.join("b.zip.part"), b"part").unwrap();
    let release = blocking_job(&session);
    assert!(session.download_remove("a.zip").is_err());
    release.send(()).unwrap();
    session.runner().wait();

    session.download_remove("a.zip").unwrap();
    assert_eq!(session.downloads_remove_unfinished().unwrap(), 1);

    assert!(!downloads.join("a.zip").exists());
    assert!(!downloads.join("b.zip.part").exists());
}

#[test]
fn the_package_a_cut_off_install_puts_back_is_never_removed_while_its_journal_exists() {
    let dir = tempfile::tempdir().unwrap();
    let session = session(dir.path());
    let paths = Samples::paths(dir.path());
    let downloads = downloads(dir.path());
    std::fs::write(downloads.join("original.msixvc"), b"the package a restore needs").unwrap();
    let journal = InstallJournal {
        original_full_name: "Microsoft.MinecraftUWP_1.0.0.0_x64__8wekyb3d8bbwe".to_string(),
        original_package: downloads.join("original.msixvc"),
        wanted_full_name: "Microsoft.MinecraftUWP_2.0.0.0_x64__8wekyb3d8bbwe".to_string(),
        staging: None,
        channel: amml_gdk::Channel::Release,
    };
    JournalStore::new(paths.gdk().journal()).write(&journal).unwrap();

    let refused = session.download_remove("original.msixvc");
    let shown = session.downloads().unwrap();

    assert!(matches!(refused, Err(BridgeError::Refused(_))));
    assert!(downloads.join("original.msixvc").is_file());
    let held = shown.files.iter().find(|file| file.id == "original.msixvc").unwrap();
    assert_eq!(held.state, amml_launcher_bridge::DownloadFileStateView::Kept);
}

#[test]
fn developer_mode_is_turned_on_only_after_an_install_failed_for_the_exe_copy() {
    let dir = tempfile::tempdir().unwrap();
    let session = session(dir.path());

    assert!(matches!(session.retry_with_developer_mode(), Err(BridgeError::Refused(_))));

    session
        .runner()
        .start(JobKind::UpdateAmml { name: "play".to_string() }, InstallSteps::for_amml(), |_| {
            Err(JobError::Launcher(LauncherError::UnknownMod("@a/b".to_string())))
        })
        .unwrap();
    session.runner().wait();
    let snapshot = session.job().unwrap();
    assert_eq!(snapshot.state, JobStateView::Failed);
    assert_eq!(snapshot.fault.unwrap().kind, FaultKindView::OperationFailed);
    assert!(matches!(session.retry_with_developer_mode(), Err(BridgeError::Refused(_))));

    let release = blocking_job(&session);
    assert!(matches!(session.retry_with_developer_mode(), Err(BridgeError::Busy)));
    release.send(()).unwrap();
    session.runner().wait();
}

#[test]
fn a_failed_exe_copy_ends_the_job_with_the_consent_needed_fault_that_unlocks_developer_mode() {
    let dir = tempfile::tempdir().unwrap();
    let session = session(dir.path());
    session
        .runner()
        .start(JobKind::UpdateAmml { name: "play".to_string() }, InstallSteps::for_amml(), |_| {
            Err(JobError::Gdk(GdkError::ExeCopyFailed { method: "plain", detail: "denied".to_string() }))
        })
        .unwrap();
    session.runner().wait();

    assert_eq!(session.job().unwrap().fault.unwrap().kind, FaultKindView::ConsentNeeded);
}

fn make_unmanaged_instance(root: &Path, name: &str) -> std::path::PathBuf {
    let folder = Samples::paths(root).gdk().instances().join(name);
    std::fs::create_dir_all(&folder).unwrap();
    let text = format!(
        "{{\"name\":\"{name}\",\"gameVersion\":\"1.26.60.05\",\"type\":\"release\",\"enableIsolation\":true,\"launchArgs\":\"\",\"envVars\":\"\"}}"
    );
    std::fs::write(folder.join("version.json"), text).unwrap();
    std::fs::write(folder.join("Minecraft.Windows.exe.bak"), b"x").unwrap();
    folder
}

fn run_setup(session: &LauncherSession<RecordingSink>, source: &str) -> amml_launcher_bridge::JobSnapshot {
    session.set_up_data(source).unwrap();
    session.runner().wait();
    session.job().unwrap()
}

#[test]
fn a_pc_with_amml_and_no_settings_gets_default_settings_and_no_instance_file_changes() {
    let dir = tempfile::tempdir().unwrap();
    let folder = make_unmanaged_instance(dir.path(), "1.26.60.05");
    let version_json = folder.join("version.json");
    let before = (std::fs::read(&version_json).unwrap(), std::fs::metadata(&version_json).unwrap().modified().unwrap());
    let session = session(dir.path());
    let paths = Samples::paths(dir.path());
    assert!(!paths.settings().exists());

    let setup = session.setup();

    assert!(!setup.needed);
    assert!(paths.settings().is_file());
    let after = (std::fs::read(&version_json).unwrap(), std::fs::metadata(&version_json).unwrap().modified().unwrap());
    assert_eq!(before, after);
    assert!(!folder.join("amml").join("instance.hcl").exists());
    let mut files: Vec<String> = std::fs::read_dir(&folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().to_string())
        .collect();
    files.sort();
    assert_eq!(files, vec!["Minecraft.Windows.exe.bak", "version.json"]);
    // the unmanaged instance is listed as it is
    let listed = session.instances().unwrap();
    assert_eq!(listed.len(), 1);
    assert!(!listed[0].managed);
}

#[test]
fn a_pc_without_amml_needs_the_first_run_and_gets_no_settings_from_the_check() {
    let dir = tempfile::tempdir().unwrap();
    let session = session(dir.path());

    let setup = session.setup();

    assert!(setup.needed);
    assert!(!Samples::paths(dir.path()).settings().exists());
}

#[test]
fn the_setup_data_job_copies_the_worlds_and_then_saves_the_settings() {
    let dir = tempfile::tempdir().unwrap();
    let paths = Samples::paths(dir.path());
    let source = paths.gdk().instances().join("old").join("Minecraft Bedrock");
    let world = source.join("Users").join("u").join("games").join("com.mojang").join("minecraftWorlds").join("w1");
    std::fs::create_dir_all(&world).unwrap();
    std::fs::write(world.join("level.dat"), b"level").unwrap();
    let session = session(dir.path());
    assert!(!paths.settings().exists());

    let snapshot = run_setup(&session, "old");

    assert_eq!(snapshot.state, JobStateView::Done, "{:?}", snapshot.fault);
    let copied =
        paths.default_data_dir().join("Minecraft Bedrock").join("Users").join("u").join("games").join("com.mojang");
    assert_eq!(std::fs::read(copied.join("minecraftWorlds").join("w1").join("level.dat")).unwrap(), b"level");
    assert!(paths.settings().is_file());
    assert!(world.join("level.dat").is_file());
    let ids: Vec<&str> = snapshot.steps.iter().map(|step| step.id.as_str()).collect();
    assert_eq!(ids, vec!["setup-check", "setup-measure", "setup-copy", "setup-settings"]);
    assert!(snapshot.steps.iter().all(|step| step.state == amml_launcher_bridge::JobStepStateView::Done));
    assert_eq!(snapshot.title_name, "old");
}

#[test]
fn a_failed_settings_save_removes_the_fresh_copy() {
    let dir = tempfile::tempdir().unwrap();
    let paths = Samples::paths(dir.path());
    let source = paths.gdk().instances().join("old").join("Minecraft Bedrock");
    std::fs::create_dir_all(source.join("minecraftWorlds").join("w1")).unwrap();
    std::fs::write(source.join("minecraftWorlds").join("w1").join("level.dat"), b"level").unwrap();
    // a folder where the settings temp file goes makes the save fail
    std::fs::create_dir_all(paths.settings().with_extension("hcl.tmp")).unwrap();
    let session = session(dir.path());

    let snapshot = run_setup(&session, "old");

    assert_eq!(snapshot.state, JobStateView::Failed);
    assert!(snapshot.fault.unwrap().restored);
    assert!(!paths.default_data_dir().join("Minecraft Bedrock").exists());
    assert!(source.join("minecraftWorlds").join("w1").join("level.dat").is_file());
}

#[test]
fn a_clean_start_saves_the_settings_and_copies_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let paths = Samples::paths(dir.path());
    let session = session(dir.path());

    let snapshot = run_setup(&session, "scratch");

    assert_eq!(snapshot.state, JobStateView::Done);
    assert!(paths.settings().is_file());
    assert!(!paths.default_data_dir().join("Minecraft Bedrock").exists());
}

#[test]
fn a_not_empty_shared_data_folder_is_merged_and_settings_are_saved() {
    let dir = tempfile::tempdir().unwrap();
    let paths = Samples::paths(dir.path());
    let source = paths.gdk().instances().join("old").join("Minecraft Bedrock");
    std::fs::create_dir_all(source.join("minecraftWorlds").join("w1")).unwrap();
    std::fs::write(source.join("minecraftWorlds").join("w1").join("level.dat"), b"level").unwrap();
    let target = paths.default_data_dir().join("Minecraft Bedrock");
    std::fs::create_dir_all(&target).unwrap();
    std::fs::write(target.join("keep.txt"), b"mine").unwrap();
    let session = session(dir.path());

    let snapshot = run_setup(&session, "old");

    assert_eq!(snapshot.state, JobStateView::Done);
    assert!(paths.settings().exists());
    assert_eq!(std::fs::read(target.join("keep.txt")).unwrap(), b"mine");
    assert!(target.join("minecraftWorlds").join("w1").join("level.dat").is_file());
}

// a session whose official registry cannot be reached, so a refresh answers at once and touches no real host
fn offline_session(root: &Path) -> LauncherSession<RecordingSink> {
    let cancel = CancelFlag::new();
    let services = CoreServices::new(Samples::paths(root), Some("https://127.0.0.1:1/".to_string()), cancel.clone());
    LauncherSession::new(services, RecordingSink::new(), cancel)
}

#[test]
fn a_refresh_after_a_registry_is_removed_sees_the_new_registry_list() {
    let dir = tempfile::tempdir().unwrap();
    let paths = Samples::paths(dir.path());
    let session = offline_session(dir.path());
    let store = SettingsStore::new(paths.clone());
    let mut settings = store.load().unwrap();
    settings.registries.push(RegistryRef::parse("https://127.0.0.1:2/").unwrap());
    store.save(&settings).unwrap();
    let before = session.refresh_registries().unwrap();
    assert_eq!(before.len(), 2);

    session.remove_registry("https://127.0.0.1:2/").unwrap();
    let after = session.refresh_registries().unwrap();

    assert_eq!(after.len(), 1);
    assert!(after[0].official);
    assert_eq!(store.load().unwrap().registries.len(), 1);
}

#[test]
fn a_launch_of_another_instance_is_not_refused_as_busy_while_a_job_runs_for_one_instance() {
    let dir = tempfile::tempdir().unwrap();
    let session = session(dir.path());
    let release = blocking_job(&session);

    let same = session.launch("play");
    let other = session.launch("other");

    assert!(matches!(same, Err(BridgeError::Busy)));
    assert!(!matches!(other, Err(BridgeError::Busy)), "{other:?}");
    release.send(()).unwrap();
    session.runner().wait();
}

#[test]
fn a_launch_of_any_instance_is_refused_as_busy_while_an_app_wide_job_runs() {
    let dir = tempfile::tempdir().unwrap();
    let session = session(dir.path());
    let (release, gate) = mpsc::channel::<()>();
    session
        .runner()
        .start(JobKind::InstallGameInput, InstallSteps::single("game-input"), move |_| {
            let _ = gate.recv_timeout(Duration::from_secs(20));
            Ok(())
        })
        .unwrap();

    let refused = session.launch("other");

    assert!(matches!(refused, Err(BridgeError::Busy)));
    release.send(()).unwrap();
    session.runner().wait();
}

#[test]
fn removing_a_registry_does_not_wait_for_a_reader_and_the_reader_does_not_keep_the_old_list() {
    let dir = tempfile::tempdir().unwrap();
    let paths = Samples::paths(dir.path());
    let official = StallingHost::start(Duration::from_millis(700));
    let extra = StallingHost::start(Duration::from_millis(700));
    let cancel = CancelFlag::new();
    let services = CoreServices::new(paths.clone(), Some(official.url()), cancel.clone());
    let session = std::sync::Arc::new(LauncherSession::new(services, RecordingSink::new(), cancel));
    let store = SettingsStore::new(paths);
    let mut settings = store.load().unwrap();
    settings.registries.push(RegistryRef::parse(&extra.url()).unwrap());
    store.save(&settings).unwrap();
    make_unmanaged_instance(dir.path(), "play");
    let reader = {
        let session = std::sync::Arc::clone(&session);
        std::thread::spawn(move || session.refresh_registries())
    };
    // a catalog search holds the manager from the moment it connects to the first host
    let manager_reader = {
        let session = std::sync::Arc::clone(&session);
        std::thread::spawn(move || session.catalog_search("play", "x"))
    };
    // the refresh reader reads the registries without the manager slot
    let deadline = std::time::Instant::now() + READER_START_LIMIT;
    while official.accepted() == 0 {
        assert!(std::time::Instant::now() < deadline, "the reader never reached the host");
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(!reader.is_finished());

    let began = std::time::Instant::now();
    session.remove_registry(&extra.url()).unwrap();
    let waited = began.elapsed();

    assert!(waited < Duration::from_millis(600), "{waited:?}");
    assert!(!reader.is_finished());
    reader.join().unwrap().unwrap();
    let _ = manager_reader.join();
    assert_eq!(session.refresh_registries().unwrap().len(), 1);
}

#[test]
fn a_clean_start_does_not_wait_for_a_reader_that_holds_the_manager() {
    let dir = tempfile::tempdir().unwrap();
    let paths = Samples::paths(dir.path());
    make_unmanaged_instance(dir.path(), "play");
    let official = StallingHost::start(Duration::from_secs(3));
    let cancel = CancelFlag::new();
    let services = CoreServices::new(paths, Some(official.url()), cancel.clone());
    let sink = RecordingSink::new();
    let session = std::sync::Arc::new(LauncherSession::new(services, sink.clone(), cancel));
    let reader = {
        let session = std::sync::Arc::clone(&session);
        std::thread::spawn(move || session.catalog_search("play", "x"))
    };
    // the reader holds the manager from the moment it connects to the host
    let deadline = std::time::Instant::now() + READER_START_LIMIT;
    while official.accepted() == 0 {
        assert!(std::time::Instant::now() < deadline, "the reader never reached the host");
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(!reader.is_finished());

    let began = std::time::Instant::now();
    let job = run_setup(&session, "scratch");
    let waited = began.elapsed();

    assert!(waited < Duration::from_secs(1), "{waited:?}");
    assert_eq!(job.state, amml_launcher_bridge::JobStateView::Done);
    assert!(!reader.is_finished());
    assert!(sink.snapshots().iter().all(|snapshot| snapshot.steps.iter().all(|step| step.id != "manager-wait")));
    let _ = reader.join();
}

#[test]
fn a_retry_after_consent_does_not_run_when_another_job_ran_during_the_prompt() {
    let dir = tempfile::tempdir().unwrap();
    let session = session(dir.path());
    session.update_amml("play").unwrap();
    session.runner().wait();
    session
        .runner()
        .start(JobKind::UpdateAmml { name: "play".to_string() }, InstallSteps::for_amml(), |_| {
            Err(JobError::Gdk(GdkError::ExeCopyFailed { method: "plain", detail: "denied".to_string() }))
        })
        .unwrap();
    session.runner().wait();
    assert_eq!(session.job().unwrap().fault.unwrap().kind, FaultKindView::ConsentNeeded);
    let before = session.job().unwrap().id;

    let answer = session.retry_after_consent(|| {
        session.runner().start(JobKind::InstallGameInput, InstallSteps::single("game-input"), |_| Ok(())).unwrap();
        session.runner().wait();
        Ok(true)
    });

    assert!(matches!(answer, Err(BridgeError::Busy)), "{answer:?}");
    assert_eq!(session.job().unwrap().id, before + 1);
    assert_eq!(session.job().unwrap().kind, "install-game-input");
}

#[test]
fn a_retry_after_consent_runs_the_job_that_failed_and_a_no_runs_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let session = session(dir.path());
    session.update_amml("play").unwrap();
    session.runner().wait();
    session
        .runner()
        .start(JobKind::UpdateAmml { name: "play".to_string() }, InstallSteps::for_amml(), |_| {
            Err(JobError::Gdk(GdkError::ExeCopyFailed { method: "plain", detail: "denied".to_string() }))
        })
        .unwrap();
    session.runner().wait();
    let before = session.job().unwrap().id;

    let declined = session.retry_after_consent(|| Ok(false));
    let id = session.retry_after_consent(|| Ok(true)).unwrap();
    session.runner().wait();

    assert!(matches!(declined, Err(BridgeError::Unavailable(_))));
    assert_eq!(id, before + 1);
    assert_eq!(session.job().unwrap().kind, "update-amml");
}

#[test]
fn guarded_calls_answer_busy_while_a_launch_is_in_flight_and_work_after_it() {
    let dir = tempfile::tempdir().unwrap();
    let session = session(dir.path());
    let downloads = downloads(dir.path());
    std::fs::write(downloads.join("a.zip"), b"zip").unwrap();
    let ticket = session.runner().begin_launch("play").unwrap();

    let removed = session.download_remove("a.zip");
    let preview = session.set_preview(true);

    assert!(matches!(removed, Err(BridgeError::Busy)));
    assert!(matches!(preview, Err(BridgeError::Busy)));
    assert!(downloads.join("a.zip").is_file());
    assert!(!Samples::paths(dir.path()).settings().exists());
    drop(ticket);
    session.download_remove("a.zip").unwrap();
    assert!(!downloads.join("a.zip").exists());
}

// an instance with one mod `@a/<mod_name>` whose `config\keys.hcl` holds `keys`
fn instance_with_mod(root: &Path, name: &str, mod_name: &str, keys: &str) -> std::path::PathBuf {
    let folder = make_unmanaged_instance(root, name);
    let mod_dir = folder.join("mods").join("amml").join("@a").join(mod_name);
    std::fs::create_dir_all(mod_dir.join("config")).unwrap();
    let manifest = format!(
        "namespace   = \"a\"\nname        = \"{mod_name}\"\nentry       = \"{mod_name}.dll\"\napi_version = 2\nversion     = \"1.0.0\"\n\nlisting {{\n  title       = \"Mod {mod_name}\"\n  summary     = \"s\"\n  authors     = [\"x\"]\n  license     = \"MIT\"\n  source      = \"https://example.org\"\n}}\n"
    );
    std::fs::write(mod_dir.join("amml.hcl"), manifest).unwrap();
    std::fs::write(mod_dir.join("config").join("keys.hcl"), keys).unwrap();
    folder
}

#[test]
fn a_settings_copy_of_a_missing_or_same_instance_is_refused_before_a_job() {
    let dir = tempfile::tempdir().unwrap();
    let session = session(dir.path());
    make_unmanaged_instance(dir.path(), "one");

    let missing = session.settings_copy("nope", "one");
    let same = session.settings_copy("one", "ONE");

    assert!(matches!(missing, Err(BridgeError::Launcher(LauncherError::NotAnInstance(_)))), "{missing:?}");
    assert!(matches!(same, Err(BridgeError::Launcher(LauncherError::SameInstance { .. }))), "{same:?}");
    assert!(session.job().is_none());
}

#[test]
fn a_create_with_a_missing_copy_source_is_refused_before_a_job() {
    let dir = tempfile::tempdir().unwrap();
    let session = session(dir.path());

    let result = session.create("new-one", "1.26.60.5", false, false, Vec::new(), Some("nope".to_string()));

    assert!(matches!(result, Err(BridgeError::Launcher(LauncherError::NotAnInstance(_)))), "{result:?}");
    assert!(session.job().is_none());
    assert!(!Samples::paths(dir.path()).gdk().instances().join("new-one").exists());
}

#[test]
fn the_settings_copy_job_copies_into_the_target() {
    let dir = tempfile::tempdir().unwrap();
    let session = session(dir.path());
    instance_with_mod(dir.path(), "old", "x", "old keys");
    let target = instance_with_mod(dir.path(), "new", "x", "new keys");

    session.settings_copy("old", "new").unwrap();
    session.runner().wait();

    let snapshot = session.job().unwrap();
    assert_eq!(snapshot.state, JobStateView::Done, "{snapshot:?}");
    assert_eq!(snapshot.title_name, "old → new");
    assert!(snapshot.steps.iter().any(|step| step.id == "copy-settings"), "{:?}", snapshot.steps);
    let keys = target.join("mods").join("amml").join("@a").join("x").join("config").join("keys.hcl");
    assert_eq!(std::fs::read_to_string(keys).unwrap(), "old keys");
}

#[test]
fn the_settings_copy_preview_lists_copied_and_not_copied_mods() {
    let dir = tempfile::tempdir().unwrap();
    let session = session(dir.path());
    let source = instance_with_mod(dir.path(), "old", "x", "old keys");
    let extra = source.join("mods").join("amml").join("@a").join("y");
    std::fs::create_dir_all(extra.join("data")).unwrap();
    std::fs::write(extra.join("amml.hcl"), "namespace = \"a\"\nname = \"y\"\nentry = \"y.dll\"\napi_version = 2\n")
        .unwrap();
    instance_with_mod(dir.path(), "new", "x", "new keys");

    let preview = session.settings_copy_preview("old", "new").unwrap();

    assert_eq!(preview.copied.len(), 1);
    assert_eq!(preview.copied[0].id, "@a/x");
    assert_eq!(preview.copied[0].name, "Mod x");
    assert_eq!(preview.copied[0].parts, vec!["config".to_string()]);
    assert_eq!(preview.not_copied.len(), 1);
    assert_eq!(preview.not_copied[0].id, "@a/y");
    assert_eq!(preview.not_copied[0].name, "@a/y");
    assert_eq!(preview.not_copied[0].reason, NotCopiedReasonView::NotInTarget);
    assert_eq!(preview.not_copied[0].detail, None);
}

// a `.mcpack` with one resource pack, written in the temp folder
fn pack_file(root: &Path, uuid: &str) -> std::path::PathBuf {
    use std::io::Write;
    let path = root.join(format!("{uuid}.mcpack"));
    let mut writer = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
    writer.start_file("manifest.json", zip::write::SimpleFileOptions::default()).unwrap();
    let text = format!(
        "{{\"header\": {{\"name\": \"Pack {uuid}\", \"uuid\": \"{uuid}\", \"version\": [1, 0, 0]}}, \"modules\": [{{\"type\": \"resources\"}}]}}"
    );
    writer.write_all(text.as_bytes()).unwrap();
    writer.finish().unwrap();
    path
}

fn shared_packs(root: &Path) -> std::path::PathBuf {
    root.join("data")
        .join("Minecraft Bedrock")
        .join("Users")
        .join("Shared")
        .join("games")
        .join("com.mojang")
        .join("resource_packs")
}

// a pack folder with a manifest; `text` is the whole manifest
fn pack_folder(folder: &Path, text: &str) {
    std::fs::create_dir_all(folder).unwrap();
    std::fs::write(folder.join("manifest.json"), text).unwrap();
}

fn manifest(name: &str, module: &str) -> String {
    format!(
        "{{\"header\": {{\"name\": \"{name}\", \"uuid\": \"u-{name}\", \"version\": [1, 0, 0]}}, \"modules\": [{{\"type\": \"{module}\"}}]}}"
    )
}

#[test]
fn instance_packs_lists_only_installed_packs_that_can_be_read() {
    let dir = tempfile::tempdir().unwrap();
    let session = session(dir.path());
    make_unmanaged_instance(dir.path(), "alpha");
    let mojang = shared_packs(dir.path()).parent().unwrap().to_path_buf();
    pack_folder(&mojang.join("resource_packs").join("good"), &manifest("Global", "resources"));
    pack_folder(&mojang.join("resource_packs").join("broken"), "not json");
    pack_folder(&mojang.join("development_behavior_packs").join("dev"), &manifest("Dev", "data"));
    let world = mojang.join("minecraftWorlds").join("w1");
    std::fs::create_dir_all(&world).unwrap();
    std::fs::write(world.join("level.dat"), "x").unwrap();
    pack_folder(&world.join("resource_packs").join("inner"), &manifest("Inner", "resources"));

    let packs = session.instance_packs("alpha").unwrap();

    let mut names: Vec<String> = packs.iter().filter_map(|pack| pack.name.clone()).collect();
    names.sort();
    assert_eq!(names, vec!["Dev".to_string(), "Global".to_string()]);
    assert_eq!(packs.len(), 2, "{packs:?}");
}

#[test]
fn import_review_names_other_shared_instances() {
    let dir = tempfile::tempdir().unwrap();
    let session = session(dir.path());
    make_unmanaged_instance(dir.path(), "alpha");
    make_unmanaged_instance(dir.path(), "beta");
    let file = pack_file(dir.path(), "u-one").display().to_string();

    let review = session.import_review(&[file], "shared").unwrap();

    assert!(review.target.shared);
    assert_eq!(review.target.instances, vec!["alpha".to_string(), "beta".to_string()]);
    assert_eq!((review.packs, review.worlds), (1, 0));
    assert!(review.files[0].refused.is_none());
    assert!(!shared_packs(dir.path()).exists());
}

#[test]
fn import_job_reports_counts() {
    let dir = tempfile::tempdir().unwrap();
    let session = session(dir.path());
    make_unmanaged_instance(dir.path(), "alpha");
    let file = pack_file(dir.path(), "u-one").display().to_string();

    session.import_start(vec![file], "shared").unwrap();
    session.runner().wait();

    let snapshot = session.job().unwrap();
    assert_eq!(snapshot.state, JobStateView::Done, "{snapshot:?}");
    assert_eq!(snapshot.title_name, "shared");
    assert_eq!(std::fs::read_dir(shared_packs(dir.path())).unwrap().count(), 1);
    assert!(snapshot.steps.iter().any(|step| step.id == "import"), "{:?}", snapshot.steps);
    assert!(shared_packs(dir.path()).join("Pack u-one").join("manifest.json").is_file());
}

#[test]
fn import_job_of_unknown_target_is_refused_before_a_job() {
    let dir = tempfile::tempdir().unwrap();
    let session = session(dir.path());
    let file = pack_file(dir.path(), "u-one").display().to_string();

    assert!(session.import_start(vec![file], "nope").is_err());
    assert!(session.job().is_none());
}

#[test]
fn import_job_refused_while_running() {
    use amml_launcher_bridge::{FaultKindView, FaultMapper, ImportJob};
    use amml_launcher_core::{DataTarget, DiskFreeSpace, InstanceGuard};
    use std::sync::Arc;

    let dir = tempfile::tempdir().unwrap();
    let paths = Samples::paths(dir.path());
    let file = pack_file(dir.path(), "u-one");
    let target = DataTarget {
        id: "shared".to_string(),
        folder: dir.path().join("data"),
        shared: true,
        instances: vec!["alpha".to_string(), "beta".to_string()],
    };
    let running =
        crate::support::RunningProcesses { images: vec![paths.instance("beta").join("Minecraft.Windows.exe")] };
    let job = ImportJob::new(InstanceGuard::new(Arc::new(running)), paths, Arc::new(DiskFreeSpace::new()));

    let result = job.run(&[file], &target, &mut |_| {}, &|| false);

    let Err(error) = result else { panic!("an import ran while a game on the folder runs") };
    assert_eq!(FaultMapper::from_launcher(&error).kind, FaultKindView::InstanceRunning);
    assert!(!shared_packs(dir.path()).exists());
}

#[test]
fn export_of_a_folder_outside_the_data_target_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let session = session(dir.path());
    make_unmanaged_instance(dir.path(), "alpha");
    let elsewhere = dir.path().join("elsewhere");
    std::fs::create_dir_all(&elsewhere).unwrap();
    let dest = dir.path().join("out.mcpack");

    let result = session.export_start("alpha", &elsewhere.display().to_string(), &dest.display().to_string());

    assert!(result.is_err());
    assert!(session.job().is_none());
    assert!(!dest.exists());
}

#[test]
fn export_job_writes_a_pack_with_its_manifest_at_the_root() {
    let dir = tempfile::tempdir().unwrap();
    let session = session(dir.path());
    make_unmanaged_instance(dir.path(), "alpha");
    session.import_start(vec![pack_file(dir.path(), "u-one").display().to_string()], "shared").unwrap();
    session.runner().wait();
    let folder = shared_packs(dir.path()).join("Pack u-one").display().to_string();
    let default = session.export_default("alpha", &folder).unwrap();
    let dest = dir.path().join(&default.file_name);

    session.export_start("alpha", &folder, &dest.display().to_string()).unwrap();
    session.runner().wait();

    let snapshot = session.job().unwrap();
    assert_eq!(snapshot.state, JobStateView::Done, "{snapshot:?}");
    assert_eq!(default.file_name, "Pack u-one.mcpack");
    assert!(default.bytes > 0);
    assert!(snapshot.steps.iter().any(|step| step.id == "export"), "{:?}", snapshot.steps);
    let zip = zip::ZipArchive::new(std::fs::File::open(&dest).unwrap()).unwrap();
    assert!(zip.index_for_name("manifest.json").is_some());
}

fn export_job(
    dir: &Path,
    running: bool,
) -> (amml_launcher_bridge::ExportJob<crate::support::RunningProcesses>, amml_launcher_core::DataTarget) {
    use amml_launcher_core::{DataTarget, InstanceGuard};
    use std::sync::Arc;
    let paths = Samples::paths(dir);
    let images = if running { vec![paths.instance("beta").join("Minecraft.Windows.exe")] } else { Vec::new() };
    let target = DataTarget {
        id: "shared".to_string(),
        folder: dir.join("data"),
        shared: true,
        instances: vec!["alpha".to_string(), "beta".to_string()],
    };
    let guard = InstanceGuard::new(Arc::new(crate::support::RunningProcesses { images }));
    (amml_launcher_bridge::ExportJob::new(guard, paths), target)
}

#[test]
fn a_world_export_is_refused_while_the_game_runs() {
    use amml_launcher_core::{ExportItem, LauncherError};
    let dir = tempfile::tempdir().unwrap();
    let (job, target) = export_job(dir.path(), true);
    let world = dir.path().join("world");
    std::fs::create_dir_all(&world).unwrap();
    std::fs::write(world.join("level.dat"), "x").unwrap();
    let dest = dir.path().join("w.mcworld");

    let result = job.run(&target, ExportItem::World, &world, &dest, &mut |_| {}, &|| false);

    assert!(matches!(result, Err(LauncherError::InstanceRunning(name)) if name == "beta"));
    assert!(!dest.exists());
}

#[test]
fn a_pack_export_runs_while_the_game_runs() {
    use amml_launcher_core::ExportItem;
    let dir = tempfile::tempdir().unwrap();
    let (job, target) = export_job(dir.path(), true);
    let pack = dir.path().join("pack");
    std::fs::create_dir_all(&pack).unwrap();
    std::fs::write(pack.join("manifest.json"), "{}").unwrap();
    let dest = dir.path().join("p.mcpack");

    job.run(&target, ExportItem::Pack, &pack, &dest, &mut |_| {}, &|| false).unwrap();

    assert!(dest.is_file());
}

#[test]
fn a_world_export_check_refuses_before_the_dialog() {
    use amml_launcher_core::{ExportItem, LauncherError};
    let dir = tempfile::tempdir().unwrap();
    let (running, target) = export_job(dir.path(), true);
    let (stopped, _) = export_job(dir.path(), false);

    assert!(
        matches!(running.check(&target, ExportItem::World), Err(LauncherError::InstanceRunning(name)) if name == "beta")
    );
    assert!(running.check(&target, ExportItem::Pack).is_ok());
    assert!(stopped.check(&target, ExportItem::World).is_ok());
}

#[test]
fn the_default_instance_is_saved_and_a_blank_name_clears_it() {
    let dir = tempfile::tempdir().unwrap();
    let session = session(dir.path());

    session.set_default_instance(Some("My World".to_string())).unwrap();
    assert_eq!(session.settings().unwrap().default_instance.as_deref(), Some("My World"));
    assert_eq!(session.default_instance().unwrap(), "My World");

    session.set_default_instance(Some(String::new())).unwrap();
    assert_eq!(session.settings().unwrap().default_instance, None);
    assert!(matches!(session.default_instance(), Err(BridgeError::Unavailable(_))));
}

#[test]
fn a_failed_command_line_launch_is_held_for_the_window_once() {
    let dir = tempfile::tempdir().unwrap();
    let session = session(dir.path());
    assert_eq!(session.take_launch_fault(), None);

    let error = session.launch("nobody").unwrap_err();
    session.hold_launch_fault(&error);

    assert_eq!(session.take_launch_fault().map(|fault| fault.kind), Some(FaultKindView::OperationFailed));
    assert_eq!(session.take_launch_fault(), None);
}

#[test]
fn a_name_typed_in_another_case_is_the_listed_folder_name() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("instances").join("MyWorld");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("version.json"), "{}").unwrap();
    std::fs::write(folder.join("Minecraft.Windows.exe.bak"), b"x").unwrap();
    std::fs::create_dir_all(dir.path().join("instances").join("empty")).unwrap();
    let session = session(dir.path());

    assert_eq!(session.listed_name("myworld"), "MyWorld");
    assert_eq!(session.listed_name("missing"), "missing");
    let listed: Vec<String> = session.instance_runs().unwrap().runs.into_iter().map(|(name, _)| name).collect();
    assert_eq!(listed, ["MyWorld"]);
}
