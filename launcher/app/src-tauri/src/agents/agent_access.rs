use super::{AgentAccessView, AgentError};
use amml_hub::{GateEntry, GateState};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use keyring_core::Entry;
use serde_json::json;

/// The agent access switch and secret, kept in the keyring entry the hub gate reads.
pub struct AgentAccess {
    hub_url: String,
}

impl AgentAccess {
    const SECRET_BYTES: usize = 32;

    pub fn new(hub_url: String) -> AgentAccess {
        AgentAccess { hub_url }
    }

    // a value the launcher cannot read shows as off, so the page can still offer the switch
    pub fn status(&self) -> Result<AgentAccessView, AgentError> {
        let state = self.read_or_replace()?;
        Ok(self.view(state.as_ref()))
    }

    /// Turns access on or off. The first time it turns on, the secret is made. Off keeps the secret.
    pub fn set_enabled(&self, on: bool) -> Result<AgentAccessView, AgentError> {
        let state = match self.read_or_replace()? {
            Some(state) if !state.secret.is_empty() => GateState { enabled: on, secret: state.secret },
            _ if on => GateState { enabled: true, secret: Self::new_secret()? },
            _ => return self.status(),
        };
        self.write(&state)?;
        Ok(self.view(Some(&state)))
    }

    /// Replaces the secret and keeps the switch as it is.
    pub fn rotate(&self) -> Result<AgentAccessView, AgentError> {
        let enabled = self.read_or_replace()?.is_some_and(|state| state.enabled);
        let state = GateState { enabled, secret: Self::new_secret()? };
        self.write(&state)?;
        Ok(self.view(Some(&state)))
    }

    fn entry() -> Result<Entry, AgentError> {
        Entry::new(GateEntry::SERVICE, GateEntry::USER).map_err(|_| AgentError::Keyring)
    }

    fn read(&self) -> Result<Option<GateState>, AgentError> {
        match Self::entry()?.get_password() {
            Ok(text) => serde_json::from_str(&text).map(Some).map_err(|_| AgentError::Unreadable),
            Err(keyring_core::Error::NoEntry) => Ok(None),
            Err(_) => Err(AgentError::Keyring),
        }
    }

    // a value the launcher cannot read counts as no entry, so the next write replaces it
    fn read_or_replace(&self) -> Result<Option<GateState>, AgentError> {
        match self.read() {
            Err(AgentError::Unreadable) => Ok(None),
            other => other,
        }
    }

    fn write(&self, state: &GateState) -> Result<(), AgentError> {
        let text = serde_json::to_string(state).map_err(|_| AgentError::Unreadable)?;
        Self::entry()?.set_password(&text).map_err(|_| AgentError::Keyring)
    }

    fn new_secret() -> Result<String, AgentError> {
        let mut bytes = [0u8; Self::SECRET_BYTES];
        getrandom::fill(&mut bytes).map_err(|_| AgentError::Random)?;
        Ok(URL_SAFE_NO_PAD.encode(bytes))
    }

    fn view(&self, state: Option<&GateState>) -> AgentAccessView {
        let live = state.filter(|state| state.enabled && !state.secret.is_empty());
        AgentAccessView {
            enabled: live.is_some(),
            hub_url: self.hub_url.clone(),
            pairing_command: live.map(|state| self.pairing_command(&state.secret)),
            pairing_json: live.map(|state| self.pairing_json(&state.secret)),
        }
    }

    fn pairing_command(&self, secret: &str) -> String {
        format!(
            "claude mcp add --transport http --scope user amml {} --header \"Authorization: Bearer {secret}\"",
            self.hub_url
        )
    }

    fn pairing_json(&self, secret: &str) -> String {
        let value = json!({
            "mcpServers": {
                "amml": {
                    "type": "http",
                    "url": self.hub_url,
                    "headers": { "Authorization": format!("Bearer {secret}") }
                }
            }
        });
        serde_json::to_string_pretty(&value).unwrap_or_default()
    }
}
