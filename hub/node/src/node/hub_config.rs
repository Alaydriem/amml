// How a hub node is set up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HubConfig {
    // the loopback port every node of the machine tries to hold
    pub port: u16,
}

impl HubConfig {
    pub fn new(port: u16) -> Self {
        Self { port }
    }
}
