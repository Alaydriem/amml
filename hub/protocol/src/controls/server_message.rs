use serde::{Deserialize, Serialize};

use super::{ControlState, InstanceControls, RefuseReason};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerMessage {
    Catalog { instances: Vec<InstanceControls> },
    State { instance: String, states: Vec<ControlState> },
    Accepted { press: u64 },
    Refused { press: u64, reason: RefuseReason },
}
