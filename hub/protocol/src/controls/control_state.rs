use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ControlState {
    pub mod_id: String,
    pub control: String,
    #[serde(default)]
    pub on: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default = "ControlState::available_by_default")]
    pub available: bool,
}

impl ControlState {
    fn available_by_default() -> bool {
        true
    }
}
