use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ControlPress {
    pub mod_id: String,
    pub control: String,
    // -1 or 1 for a stepper, 0 for every other kind.
    pub step: i8,
}
