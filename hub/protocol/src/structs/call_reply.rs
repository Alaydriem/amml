use serde::{Deserialize, Serialize};

use super::{CallFailure, RouteReply, ToolReply};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CallReply {
    Tool(ToolReply),
    Route(RouteReply),
    Failed(CallFailure),
    Done,
}
