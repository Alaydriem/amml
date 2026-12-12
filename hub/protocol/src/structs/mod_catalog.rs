use serde::{Deserialize, Serialize};

use super::{RouteSpec, ToolSpec};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModCatalog {
    pub module: String,
    pub tools: Vec<ToolSpec>,
    pub routes: Vec<RouteSpec>,
}
