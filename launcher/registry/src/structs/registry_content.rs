use std::collections::BTreeMap;

use super::{AmmlSection, ModDocument};

/// What a registry tree is built from. `mods` and `icons` use the key (namespace, name).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistryContent {
    pub name: String,
    pub amml: AmmlSection,
    pub mods: BTreeMap<(String, String), ModDocument>,
    // PNG bytes of each mod that has an icon
    pub icons: BTreeMap<(String, String), Vec<u8>>,
}
