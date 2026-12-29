use serde::{Deserialize, Serialize};

use super::ControlKind;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ControlSpec {
    pub id: String,
    pub label: String,
    pub kind: ControlKind,
    // SVG text. A stepper uses `icon` for step down and `icon_on` for step up.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon_on: Option<String>,
    // `#RRGGBB`
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accent: Option<String>,
    // the id of the control of the same group that a press acts on, for a control that stands for another one
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
}
