use super::{AccessError, AccessStore, AgentAccessView};
use amml_hub::{GateEntry, GateState};
use serde_json::json;

/// The agent access switch and secret, kept in the keyring entry the hub gate reads.
pub struct AgentAccess {
    hub_url: String,
    store: AccessStore,
}

impl AgentAccess {
    pub fn new(hub_url: String) -> AgentAccess {
        AgentAccess { hub_url, store: AccessStore::new(GateEntry::USER) }
    }

    // a value the launcher cannot read shows as off, so the page can still offer the switch
    pub fn status(&self) -> Result<AgentAccessView, AccessError> {
        let state = self.store.state()?;
        Ok(self.view(state.as_ref()))
    }

    /// Turns access on or off. The first time it turns on, the secret is made. Off keeps the secret.
    pub fn set_enabled(&self, on: bool) -> Result<AgentAccessView, AccessError> {
        let state = self.store.set_enabled(on)?;
        Ok(self.view(state.as_ref()))
    }

    /// Replaces the secret and keeps the switch as it is.
    pub fn rotate(&self) -> Result<AgentAccessView, AccessError> {
        let state = self.store.rotate()?;
        Ok(self.view(Some(&state)))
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
