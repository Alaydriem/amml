use amml_hub_protocol::{CallReply, CallRequest, NodeCatalog};

// What one process offers the hub: its catalog of tools and routes, and the way to run a call. The hub calls every
// method on a blocking thread, so an implementation may wait.
pub trait LocalNode: Send + Sync + 'static {
    fn catalog(&self) -> NodeCatalog;

    // changes whenever `catalog` would answer differently; the hub reads it about once a second
    fn catalog_version(&self) -> u64;

    fn call(&self, request: CallRequest) -> CallReply;
}
