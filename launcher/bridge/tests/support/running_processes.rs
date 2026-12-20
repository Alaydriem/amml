use amml_gdk::{GdkError, ProcessInspector};
use std::path::PathBuf;

// A process list in which the given game executables run.
pub struct RunningProcesses {
    pub images: Vec<PathBuf>,
}

impl ProcessInspector for RunningProcesses {
    fn image_paths(&self, _exe_name: &str) -> Result<Vec<(u32, PathBuf)>, GdkError> {
        Ok(self.images.iter().enumerate().map(|(index, image)| (index as u32 + 100, image.clone())).collect())
    }
}
