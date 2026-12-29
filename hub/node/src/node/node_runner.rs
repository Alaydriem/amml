use std::sync::Arc;

use amml_hub_protocol::{CallFailure, CallReply, CallRequest, ControlState, NodeCatalog};

use super::LocalNode;

// Runs the blocking methods of a `LocalNode` on blocking threads. A call that panics gives `Panicked`.
pub struct NodeRunner<L: LocalNode> {
    node: Arc<L>,
}

impl<L: LocalNode> NodeRunner<L> {
    pub fn new(node: Arc<L>) -> Self {
        Self { node }
    }

    pub fn new_shared(node: Arc<L>) -> Arc<Self> {
        Arc::new(Self::new(node))
    }

    pub async fn call(&self, request: CallRequest) -> CallReply {
        let node = Arc::clone(&self.node);
        match tokio::task::spawn_blocking(move || node.call(request)).await {
            Ok(reply) => reply,
            Err(_) => CallReply::Failed(CallFailure::Panicked),
        }
    }

    // the catalog now; empty when the node panics
    pub async fn catalog(&self) -> NodeCatalog {
        let node = Arc::clone(&self.node);
        tokio::task::spawn_blocking(move || node.catalog()).await.unwrap_or_default()
    }

    // the catalog version now; None when the node panics
    pub async fn version(&self) -> Option<u64> {
        let node = Arc::clone(&self.node);
        tokio::task::spawn_blocking(move || node.catalog_version()).await.ok()
    }

    // the control states now; None when the node panics
    pub async fn control_states(&self) -> Option<Vec<ControlState>> {
        let node = Arc::clone(&self.node);
        tokio::task::spawn_blocking(move || node.control_states()).await.ok()
    }

    // the version of the control states now; None when the node panics
    pub async fn control_version(&self) -> Option<u64> {
        let node = Arc::clone(&self.node);
        tokio::task::spawn_blocking(move || node.control_version()).await.ok()
    }
}
