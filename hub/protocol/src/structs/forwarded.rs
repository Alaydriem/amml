use serde::{Deserialize, Serialize};

use super::CallRequest;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Forwarded {
    pub call: u64,
    pub request: CallRequest,
}
