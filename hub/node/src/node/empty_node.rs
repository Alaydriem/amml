use amml_hub_protocol::{CallFailure, CallReply, CallRequest, NodeCatalog};

use super::LocalNode;

// A node with no tools and no routes.
#[derive(Debug, Clone, Copy, Default)]
pub struct EmptyNode;

impl EmptyNode {
    pub fn new() -> Self {
        Self
    }
}

impl LocalNode for EmptyNode {
    fn catalog(&self) -> NodeCatalog {
        NodeCatalog::default()
    }

    fn catalog_version(&self) -> u64 {
        0
    }

    fn call(&self, _request: CallRequest) -> CallReply {
        CallReply::Failed(CallFailure::NotFound)
    }
}
