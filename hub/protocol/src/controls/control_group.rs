use serde::{Deserialize, Serialize};

use super::ControlSpec;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ControlGroup {
    pub mod_id: String,
    pub name: String,
    // Base64 text of the PNG file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon_png: Option<String>,
    pub controls: Vec<ControlSpec>,
}
