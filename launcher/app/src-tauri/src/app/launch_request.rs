// The instance a command line asks the launcher to start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LaunchRequest {
    Named(String),
    Default,
}
