use crate::app::Session;
use amml_launcher_bridge::{BridgeError, InstanceView};
use amml_launcher_core::LaunchState;

// What the launcher node needs from the launcher: the instances it lists and the launch of one.
pub trait LauncherPort: Send + Sync + 'static {
    fn instances(&self) -> Result<Vec<InstanceView>, BridgeError>;

    fn launch(&self, name: &str) -> Result<LaunchState, BridgeError>;
}

impl LauncherPort for Session {
    fn instances(&self) -> Result<Vec<InstanceView>, BridgeError> {
        Session::instances(self)
    }

    fn launch(&self, name: &str) -> Result<LaunchState, BridgeError> {
        Session::launch(self, name)
    }
}
