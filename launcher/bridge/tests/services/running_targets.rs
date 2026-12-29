use crate::support::{RunningProcesses, Samples};
use amml_launcher_bridge::RunningTargets;
use amml_launcher_core::{DataTarget, InstanceGuard, RunningGame};
use std::sync::Arc;
use std::time::SystemTime;

fn shared(names: &[&str]) -> DataTarget {
    DataTarget {
        id: DataTarget::SHARED_ID.to_string(),
        folder: std::path::PathBuf::from("C:\\data"),
        shared: true,
        instances: names.iter().map(|name| name.to_string()).collect(),
    }
}

fn launched(name: &str) -> RunningGame {
    RunningGame { pid: 7, instance: name.to_string(), started: SystemTime::now() }
}

#[test]
fn a_game_this_launcher_did_not_start_marks_the_target_running() {
    let dir = tempfile::tempdir().unwrap();
    let paths = Samples::paths(dir.path());
    let processes = RunningProcesses { images: vec![paths.instance("beta").join("Minecraft.Windows.exe")] };
    let running = RunningTargets::new(InstanceGuard::new(Arc::new(processes)), paths);

    assert_eq!(running.names(&[shared(&["alpha", "beta"])], &[]), vec!["beta".to_string()]);
}

#[test]
fn launched_and_found_names_join_once() {
    let dir = tempfile::tempdir().unwrap();
    let paths = Samples::paths(dir.path());
    let processes = RunningProcesses { images: vec![paths.instance("beta").join("Minecraft.Windows.exe")] };
    let running = RunningTargets::new(InstanceGuard::new(Arc::new(processes)), paths);

    let names = running.names(&[shared(&["alpha", "beta"])], &[launched("beta"), launched("alpha")]);

    assert_eq!(names, vec!["alpha".to_string(), "beta".to_string()]);
}

#[test]
fn each_instance_says_whether_a_game_runs_from_its_folder_or_this_launcher_started_it() {
    let dir = tempfile::tempdir().unwrap();
    let paths = Samples::paths(dir.path());
    let processes = RunningProcesses { images: vec![paths.instance("beta").join("Minecraft.Windows.exe")] };
    let folders =
        ["alpha", "beta", "gamma"].iter().map(|name| (name.to_string(), paths.instance(name))).collect::<Vec<_>>();
    let running = RunningTargets::new(InstanceGuard::new(Arc::new(processes)), paths);

    let runs = running.runs(folders, &[launched("gamma")]);

    assert_eq!(runs.runs, vec![("alpha".to_string(), false), ("beta".to_string(), true), ("gamma".to_string(), true)]);
    assert_eq!(runs.fault, None);
}
