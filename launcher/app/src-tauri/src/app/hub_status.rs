use super::HubHost;
use amml_hub::HubRole;
use serde::Serialize;

// What the window shows of the hub: the MCP address and this node's role.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct HubStatus {
    pub url: String,
    pub role: String,
}

impl HubStatus {
    pub fn new(url: String, role: HubRole) -> Self {
        let role = match role {
            HubRole::Hub => "hub",
            HubRole::Member => "member",
            HubRole::Off => "off",
            HubRole::Stalled => "stalled",
        };
        Self { url, role: role.to_string() }
    }

    // the status of a launcher whose host did not start
    pub fn unavailable() -> Self {
        Self::new(format!("http://127.0.0.1:{}/mcp", HubHost::PORT), HubRole::Off)
    }
}
