use amml_gdk::{DownloadProgress, ProcessInspector};
use amml_launcher_core::{
    CoreProgress, DataReader, DataTarget, FreeSpace, ImportOutcome, ImportReviewer, Importer, InstanceGuard,
    LauncherError, LauncherPaths,
};
use std::path::PathBuf;
use std::sync::Arc;

// The work of one import job: the files are reviewed again (they may have changed since the dialog showed them),
// then written. The process inspector is a parameter, so a test can show a running game.
pub struct ImportJob<P: ProcessInspector> {
    guard: InstanceGuard<P>,
    paths: LauncherPaths,
    space: Arc<dyn FreeSpace>,
}

impl<P: ProcessInspector> ImportJob<P> {
    pub fn new(guard: InstanceGuard<P>, paths: LauncherPaths, space: Arc<dyn FreeSpace>) -> ImportJob<P> {
        ImportJob { guard, paths, space }
    }

    pub fn run(
        &self,
        files: &[PathBuf],
        target: &DataTarget,
        progress: &mut dyn FnMut(CoreProgress),
        cancelled: &dyn Fn() -> bool,
    ) -> Result<ImportOutcome, LauncherError> {
        let review = ImportReviewer::new(DataReader::new(), Arc::clone(&self.space)).review(files, target);
        let detail = target.id.clone();
        let outcome = Importer::new(self.guard.clone(), self.paths.clone(), Arc::clone(&self.space)).apply(
            &review,
            &mut |done, total| {
                progress(CoreProgress::Importing {
                    detail: detail.clone(),
                    progress: DownloadProgress { bytes_done: done, bytes_total: total },
                })
            },
            cancelled,
        )?;
        curia::info!("an import ended", { packs: outcome.packs, worlds: outcome.worlds });
        Ok(outcome)
    }
}
