use std::path::{Component, Path, PathBuf};

// One text per folder, so two spellings of the same Windows path compare equal: lower case, backslashes, no `\\?\`
// prefix, no `.` parts and no trailing separator.
pub struct PathKey;

impl PathKey {
    pub fn of(path: &Path) -> String {
        let text = path.to_string_lossy().replace('/', "\\");
        let text = text.strip_prefix("\\\\?\\").unwrap_or(&text).to_string();
        let cleaned: PathBuf = Path::new(&text).components().filter(|part| *part != Component::CurDir).collect();
        cleaned.to_string_lossy().to_lowercase().trim_end_matches('\\').to_string()
    }
}
