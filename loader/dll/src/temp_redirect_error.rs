use std::path::PathBuf;

/// Why the temp folder of the process could not be pointed at the instance folder.
#[derive(Debug, thiserror::Error)]
pub enum TempRedirectError {
    #[error("cannot prepare the temp folder {}: {source}", path.display())]
    Folder { path: PathBuf, source: std::io::Error },
    #[error("cannot set the {name} variable: Windows error {code}")]
    Variable { name: &'static str, code: u32 },
}
