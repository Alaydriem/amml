use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToolSpec {
    pub name: String,
    pub description: String,
    pub input_schema: Value,
    pub default_timeout_ms: u64,
    pub max_timeout_ms: u64,
    pub timeout_field: Option<String>,
}
