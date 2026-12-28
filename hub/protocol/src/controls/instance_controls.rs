use std::sync::Arc;

use serde::{Deserialize, Serialize};

use super::ControlGroup;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstanceControls {
    pub id: String,
    // shared, so that the hub copies no icon to send them
    pub groups: Arc<Vec<ControlGroup>>,
}
