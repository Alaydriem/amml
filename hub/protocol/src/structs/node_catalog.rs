use serde::{Deserialize, Serialize};

use super::ModCatalog;
use crate::controls::ControlGroup;

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct NodeCatalog {
    pub mods: Vec<ModCatalog>,
    #[serde(default)]
    pub controls: Vec<ControlGroup>,
}
