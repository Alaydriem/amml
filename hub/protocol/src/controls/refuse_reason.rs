use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RefuseReason {
    NotFound,
    Unavailable,
    // No instance was named and two or more instances have the control, available or not.
    Ambiguous,
    // The instance did not take the call.
    Failed,
}
