use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::RouteMethod;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RouteSpec {
    pub method: RouteMethod,
    pub path: String,
    pub tag: String,
    pub operation_id: String,
    pub summary: String,
    pub timeout_ms: u64,
    pub request_schema: Option<Value>,
    pub response_schema: Option<Value>,
}
