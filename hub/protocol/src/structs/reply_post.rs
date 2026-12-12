use serde::{Deserialize, Serialize};

use super::CallReply;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReplyPost {
    pub id: String,
    pub call: u64,
    pub reply: CallReply,
}
