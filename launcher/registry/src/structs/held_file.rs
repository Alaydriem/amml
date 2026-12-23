use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{AmmlRelease, HeldMod};

/// `preview/held.json`, the releases that are not public yet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeldFile {
    pub schema: u32,
    // newest first
    pub amml: Vec<AmmlRelease>,
    // by id, then newest first
    pub mods: Vec<HeldMod>,
    // AMML version that was never listed to the public version that took its place
    pub replaced: BTreeMap<String, String>,
}

impl HeldFile {
    pub const SCHEMA: u32 = 1;
}

impl Default for HeldFile {
    fn default() -> Self {
        Self { schema: Self::SCHEMA, amml: Vec::new(), mods: Vec::new(), replaced: BTreeMap::new() }
    }
}
