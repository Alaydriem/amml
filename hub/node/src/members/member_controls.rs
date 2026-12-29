use std::sync::Arc;

use amml_hub_protocol::{ControlGroup, ControlState};

use crate::node::InstanceId;

// The controls of one instance and their states, as the registry holds them at one moment.
#[derive(Debug, Clone, PartialEq)]
pub struct MemberControls {
    pub id: InstanceId,
    pub groups: Arc<Vec<ControlGroup>>,
    pub states: Vec<ControlState>,
}
