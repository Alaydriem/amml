use amml_hub_protocol::NodeCatalog;

use crate::node::InstanceId;

// One instance the hub knows: its id, process, whether it is the hub itself, and what it offers.
#[derive(Debug, Clone, PartialEq)]
pub struct MemberInfo {
    pub id: InstanceId,
    pub pid: u32,
    // the hub's own instance: its calls skip HTTP
    pub local: bool,
    pub catalog: NodeCatalog,
}

impl MemberInfo {
    pub fn new(id: InstanceId, pid: u32, local: bool, catalog: NodeCatalog) -> Self {
        Self { id, pid, local, catalog }
    }
}
