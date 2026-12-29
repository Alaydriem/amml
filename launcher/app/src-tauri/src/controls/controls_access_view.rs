use serde::Serialize;

/// What the settings page shows about Stream Deck access. The pairing text is present only while access is on.
// No `Debug`: the pairing text holds the secret.
#[derive(Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ControlsAccessView {
    pub enabled: bool,
    pub url: String,
    pub pairing: Option<String>,
}
