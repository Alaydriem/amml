use super::ControlsAccessView;
use crate::agents::{AccessError, AccessStore};
use amml_hub::{GateEntry, GateState};
use serde_json::json;
use std::path::Path;

/// The Stream Deck access switch and secret, kept in the keyring entry the `/controls` gate reads.
pub struct ControlsAccess {
    url: String,
    launcher: String,
    store: AccessStore,
}

impl ControlsAccess {
    // the execution alias of the MSIX package
    const ALIAS: &'static str = "amml-launcher-app.exe";

    pub fn new(url: String, launcher: String) -> ControlsAccess {
        ControlsAccess { url, launcher, store: AccessStore::new(GateEntry::CONTROLS_USER) }
    }

    // the program a plugin starts: the folder of a packaged install changes with each update, so its alias is used
    pub fn launcher_path(packaged: bool, exe: &Path, local_app_data: Option<&Path>) -> String {
        match local_app_data {
            Some(local) if packaged => {
                local.join("Microsoft").join("WindowsApps").join(Self::ALIAS).display().to_string()
            }
            _ => exe.display().to_string(),
        }
    }

    pub fn status(&self) -> Result<ControlsAccessView, AccessError> {
        let state = self.store.state()?;
        Ok(self.view(state.as_ref()))
    }

    /// Turns access on or off. The first time it turns on, the secret is made. Off keeps the secret.
    pub fn set_enabled(&self, on: bool) -> Result<ControlsAccessView, AccessError> {
        let state = self.store.set_enabled(on)?;
        Ok(self.view(state.as_ref()))
    }

    /// Replaces the secret and keeps the switch as it is.
    pub fn rotate(&self) -> Result<ControlsAccessView, AccessError> {
        let state = self.store.rotate()?;
        Ok(self.view(Some(&state)))
    }

    fn view(&self, state: Option<&GateState>) -> ControlsAccessView {
        let live = state.filter(|state| state.enabled && !state.secret.is_empty());
        ControlsAccessView {
            enabled: live.is_some(),
            url: self.url.clone(),
            pairing: live.map(|state| self.pairing(&state.secret)),
        }
    }

    // one line: the plugin takes it in a single text field
    fn pairing(&self, secret: &str) -> String {
        json!({"url": self.url, "secret": secret, "launcher": self.launcher}).to_string()
    }
}
