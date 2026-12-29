use amml_hub_protocol::{CallReply, CallRequest, ControlState, NodeCatalog};

// What one process offers the hub: its catalog of tools and routes, and the way to run a call. The hub calls every
// method on a blocking thread, so an implementation may wait.
pub trait LocalNode: Send + Sync + 'static {
    fn catalog(&self) -> NodeCatalog;

    // changes whenever `catalog` would answer differently; the hub reads it about once a second
    fn catalog_version(&self) -> u64;

    // the state of each control now; read only when `control_version` changed
    fn control_states(&self) -> Vec<ControlState> {
        Vec::new()
    }

    // changes whenever `control_states` would answer differently; the hub reads it ten times a second, so it must be
    // cheap
    fn control_version(&self) -> u64 {
        0
    }

    fn call(&self, request: CallRequest) -> CallReply;
}
