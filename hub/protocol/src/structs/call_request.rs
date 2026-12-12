use serde::{Deserialize, Serialize};

use super::CallBody;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CallRequest {
    pub module: String,
    pub name: String,
    pub body: CallBody,
    pub deadline_ms: u64,
}
