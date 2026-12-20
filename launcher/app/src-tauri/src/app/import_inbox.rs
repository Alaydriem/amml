use std::path::{Path, PathBuf};
use std::sync::Mutex;

// The import files Windows hands the launcher: on a cold start in its own arguments, and from a second start
// through the single-instance callback. The window takes them once it is ready.
pub struct ImportInbox {
    paths: Mutex<Vec<PathBuf>>,
}

impl Default for ImportInbox {
    fn default() -> Self {
        Self::new()
    }
}

impl ImportInbox {
    const EXTENSIONS: [&'static str; 3] = ["mcpack", "mcaddon", "mcworld"];

    pub fn new() -> ImportInbox {
        ImportInbox { paths: Mutex::new(Vec::new()) }
    }

    // Keeps the arguments that name an existing `.mcpack`, `.mcaddon` or `.mcworld` file, each once. A relative
    // argument is read against `cwd`. Gives how many new paths were kept.
    pub fn push_args(&self, args: &[String], cwd: &Path) -> usize {
        let Ok(mut held) = self.paths.lock() else {
            return 0;
        };
        let mut added = 0;
        for arg in args {
            let path = PathBuf::from(arg);
            let path = if path.is_absolute() { path } else { cwd.join(path) };
            if !Self::importable(&path) {
                if path.extension().is_some_and(|ext| Self::known(&ext.to_string_lossy())) {
                    curia::warn!("an import file from Windows does not exist", { path: path.display().to_string() });
                }
                continue;
            }
            let key = path.to_string_lossy().to_lowercase();
            if held.iter().any(|kept| kept.to_string_lossy().to_lowercase() == key) {
                continue;
            }
            held.push(path);
            added += 1;
        }
        added
    }

    pub fn take(&self) -> Vec<PathBuf> {
        match self.paths.lock() {
            Ok(mut held) => std::mem::take(&mut *held),
            Err(_) => Vec::new(),
        }
    }

    fn importable(path: &Path) -> bool {
        path.is_file() && path.extension().is_some_and(|ext| Self::known(&ext.to_string_lossy()))
    }

    fn known(ext: &str) -> bool {
        Self::EXTENSIONS.contains(&ext.to_lowercase().as_str())
    }
}
