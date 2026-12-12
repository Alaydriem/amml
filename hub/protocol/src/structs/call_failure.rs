use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CallFailure {
    NotFound,
    Closed,
    Busy,
    Timeout,
    Panicked,
    TooLarge,
    Bad(String),
}
