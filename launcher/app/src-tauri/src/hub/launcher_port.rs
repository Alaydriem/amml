use amml_launcher_bridge::{BridgeError, InstanceRuns, InstanceView};
use amml_launcher_core::LaunchState;

// What the launcher node needs from the launcher: the instances it lists and the launch of one.
pub trait LauncherPort: Send + Sync + 'static {
    fn instances(&self) -> Result<Vec<InstanceView>, BridgeError>;

    fn launch(&self, name: &str) -> Result<LaunchState, BridgeError>;

    // the instances and which run, for the controls; far cheaper than `instances`
    fn runs(&self) -> Result<InstanceRuns, BridgeError>;

    // false while no client of the controls can be there: then nothing is listed for them
    fn controls_wanted(&self) -> bool;

    // the instance that the default control starts; an error when none is set
    fn default_instance(&self) -> Result<String, BridgeError>;

    // a launch that nobody waits for: the launcher itself shows why it failed
    fn launch_from_control(&self, name: &str);
}
