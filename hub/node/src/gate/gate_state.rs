use serde::{Deserialize, Serialize};

/// The value the launcher keeps in the keyring entry.
#[derive(Clone, Serialize, Deserialize)]
pub struct GateState {
    pub enabled: bool,
    pub secret: String,
}
