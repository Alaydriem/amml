use crate::InstanceRuns;
use amml_gdk::ProcessInspector;
use amml_launcher_core::{DataTarget, InstanceGuard, LauncherPaths, RunningGame};

// The instances whose game runs: the games this launcher started and any game process running from an instance
// folder, so a game started by another launcher, the hub or a test runner counts too.
pub struct RunningTargets<P: ProcessInspector> {
    guard: InstanceGuard<P>,
    paths: LauncherPaths,
}

impl<P: ProcessInspector> RunningTargets<P> {
    pub fn new(guard: InstanceGuard<P>, paths: LauncherPaths) -> RunningTargets<P> {
        RunningTargets { guard, paths }
    }

    // Each instance of `folders` (name, folder), in their order, by the same rule as `names`.
    pub fn runs(&self, folders: Vec<(String, std::path::PathBuf)>, launched: &[RunningGame]) -> InstanceRuns {
        let (found, fault) = match self.guard.running_in(&folders) {
            Ok(found) => (found, None),
            Err(error) => (Vec::new(), Some(error.to_string())),
        };
        let found: std::collections::HashSet<String> =
            launched.iter().map(|game| game.instance.clone()).chain(found).collect();
        let runs = folders
            .into_iter()
            .map(|(name, _)| {
                let running = found.contains(&name);
                (name, running)
            })
            .collect();
        InstanceRuns { runs, fault }
    }

    // Sorted, each name once. When the process list cannot be read, the launched games still count.
    pub fn names(&self, targets: &[DataTarget], launched: &[RunningGame]) -> Vec<String> {
        let instances: Vec<(String, std::path::PathBuf)> = targets
            .iter()
            .flat_map(|target| target.instances.iter())
            .map(|name| (name.clone(), self.paths.instance(name)))
            .collect();
        let mut names: Vec<String> = launched.iter().map(|game| game.instance.clone()).collect();
        match self.guard.running_in(&instances) {
            Ok(found) => names.extend(found),
            Err(error) => curia::warn!("the game processes were not read", { error: error.to_string() }),
        }
        names.sort();
        names.dedup();
        names
    }
}
