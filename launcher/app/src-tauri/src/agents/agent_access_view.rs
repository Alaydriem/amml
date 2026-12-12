use serde::Serialize;

/// What the settings page shows about agent access. The pairing text is present only while access is on.
// No `Debug`: the pairing fields hold the secret.
#[derive(Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AgentAccessView {
    pub enabled: bool,
    pub hub_url: String,
    pub pairing_command: Option<String>,
    pub pairing_json: Option<String>,
}
