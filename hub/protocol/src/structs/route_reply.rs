use serde::{Deserialize, Serialize};

use super::BodyEncoding;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RouteReply {
    pub status: u16,
    pub content_type: String,
    pub body: String,
    pub body_encoding: BodyEncoding,
}
