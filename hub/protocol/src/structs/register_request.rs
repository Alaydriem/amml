use serde::{Deserialize, Serialize};

use super::NodeCatalog;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RegisterRequest {
    pub id: String,
    pub pid: u32,
    pub catalog: NodeCatalog,
}
