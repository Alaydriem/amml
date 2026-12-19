use crate::ModId;
use std::path::PathBuf;

// One mod whose settings are copied: the folders of the mod in both instances and the parts found in the source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingsCopyRow {
    pub id: ModId,
    pub from: PathBuf,
    pub to: PathBuf,
    // `config`, `data` or both, in that order
    pub parts: Vec<&'static str>,
    // the size of the parts in the source
    pub bytes: u64,
}
