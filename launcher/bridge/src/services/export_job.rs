use amml_gdk::{DownloadProgress, ProcessInspector};
use amml_launcher_core::{CoreProgress, DataTarget, ExportItem, Exporter, InstanceGuard, LauncherError, LauncherPaths};
use std::path::Path;

// The work of one export job. A world is refused while a game runs on its data folder, because the game writes its
// files while it runs; a pack is read only. The process inspector is a parameter, so a test can show a running game.
pub struct ExportJob<P: ProcessInspector> {
    guard: InstanceGuard<P>,
    paths: LauncherPaths,
}

impl<P: ProcessInspector> ExportJob<P> {
    pub fn new(guard: InstanceGuard<P>, paths: LauncherPaths) -> ExportJob<P> {
        ExportJob { guard, paths }
    }

    // A world cannot be exported while a game runs on its data folder; the app asks this before the save dialog.
    pub fn check(&self, target: &DataTarget, item: ExportItem) -> Result<(), LauncherError> {
        if item == ExportItem::World {
            for name in &target.instances {
                self.guard.ensure_stopped(&self.paths.instance(name), name)?;
            }
        }
        Ok(())
    }

    pub fn run(
        &self,
        target: &DataTarget,
        item: ExportItem,
        folder: &Path,
        dest: &Path,
        progress: &mut dyn FnMut(CoreProgress),
        cancelled: &dyn Fn() -> bool,
    ) -> Result<u64, LauncherError> {
        self.check(target, item)?;
        let detail = dest.file_name().map(|name| name.to_string_lossy().to_string()).unwrap_or_default();
        let written = Exporter::new().export(
            folder,
            dest,
            &mut |done, total| {
                progress(CoreProgress::Exporting {
                    detail: detail.clone(),
                    progress: DownloadProgress { bytes_done: done, bytes_total: total },
                })
            },
            cancelled,
        )?;
        curia::info!("an export ended", { bytes: written });
        Ok(written)
    }
}
