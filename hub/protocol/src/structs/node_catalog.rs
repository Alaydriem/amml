use serde::{Deserialize, Serialize};

use super::ModCatalog;

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct NodeCatalog {
    pub mods: Vec<ModCatalog>,
}
