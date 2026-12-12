use amml_hub_protocol::ToolSpec;

use crate::node::InstanceId;

// One tool of one instance: the instance, the module that owns the tool, and the tool as that instance registered it.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolOffer {
    pub instance: InstanceId,
    pub module: String,
    pub spec: ToolSpec,
}
