use super::PathKey;
use crate::LauncherError;
use amml_gdk::ProcessInspector;
use std::path::{Path, PathBuf};
use std::sync::Arc;

// Refuses a change to an instance while the game runs from it.
pub struct InstanceGuard<P: ProcessInspector> {
    processes: Arc<P>,
}

impl<P: ProcessInspector> Clone for InstanceGuard<P> {
    fn clone(&self) -> Self {
        InstanceGuard { processes: Arc::clone(&self.processes) }
    }
}

impl<P: ProcessInspector> InstanceGuard<P> {
    const EXE_NAME: &'static str = "Minecraft.Windows.exe";

    pub fn new(processes: Arc<P>) -> InstanceGuard<P> {
        InstanceGuard { processes }
    }

    // `InstanceRunning` when a process's image path is `<instance>\Minecraft.Windows.exe`, whatever the case or slashes
    pub fn ensure_stopped(&self, instance: &Path, name: &str) -> Result<(), LauncherError> {
        let images = self.images()?;
        if images.iter().any(|image| Self::keys(instance).contains(image)) {
            return Err(LauncherError::InstanceRunning(name.to_string()));
        }
        Ok(())
    }

    // The names of `instances` (name, folder) whose folder runs the game, in the given order, from one process read.
    pub fn running_in(&self, instances: &[(String, PathBuf)]) -> Result<Vec<String>, LauncherError> {
        let images = self.images()?;
        // no game runs: no folder has to be resolved
        if images.is_empty() {
            return Ok(Vec::new());
        }
        Ok(instances
            .iter()
            .filter(|(_, folder)| Self::keys(folder).iter().any(|key| images.contains(key)))
            .map(|(name, _)| name.clone())
            .collect())
    }

    fn images(&self) -> Result<Vec<String>, LauncherError> {
        Ok(self
            .processes
            .image_paths(Self::EXE_NAME)?
            .into_iter()
            .filter(|(_, image)| !image.as_os_str().is_empty())
            .map(|(_, image)| PathKey::of(&image))
            .collect())
    }

    // the game path in the folder as given and, when it exists, as resolved
    fn keys(instance: &Path) -> Vec<String> {
        let mut wanted = vec![PathKey::of(&instance.join(Self::EXE_NAME))];
        if let Ok(canonical) = std::fs::canonicalize(instance) {
            wanted.push(PathKey::of(&canonical.join(Self::EXE_NAME)));
        }
        wanted
    }
}
