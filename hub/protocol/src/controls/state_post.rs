use serde::{Deserialize, Serialize};

use super::ControlState;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatePost {
    pub id: String,
    pub states: Vec<ControlState>,
}
