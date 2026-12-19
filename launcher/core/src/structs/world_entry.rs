use crate::WorldPackRef;
use std::path::PathBuf;
use std::time::SystemTime;

// One world folder of a data folder. `readable` is false when it has no `level.dat`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorldEntry {
    pub folder: PathBuf,
    // the folder name
    pub id: String,
    pub name: String,
    pub mode: Option<String>,
    pub bytes: u64,
    pub last_played: Option<SystemTime>,
    pub packs: Vec<WorldPackRef>,
    pub readable: bool,
}
