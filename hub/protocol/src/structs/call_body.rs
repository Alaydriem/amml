use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::RouteRequest;
use crate::controls::ControlPress;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CallBody {
    Tool(Value),
    Route(RouteRequest),
    Control(ControlPress),
}
