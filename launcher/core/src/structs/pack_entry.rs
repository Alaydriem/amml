use crate::{PackManifest, PackPlace};
use std::path::PathBuf;

// One pack folder of a data folder. `manifest` is `None` when its `manifest.json` cannot be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackEntry {
    pub folder: PathBuf,
    pub manifest: Option<PackManifest>,
    pub place: PackPlace,
    // how many worlds list this pack
    pub used_by: u32,
    // the folder, or the folder that holds it, is a junction or a symbolic link
    pub linked: bool,
}
