use std::sync::Arc;

use keyring_core::CredentialStore;

use super::GateState;

/// The keyring entries that hold an access switch and its secret: one for agents, one for `/controls`.
pub struct GateEntry;

impl GateEntry {
    pub const SERVICE: &'static str = "com.alaydriem.amml.launcher";
    pub const USER: &'static str = "com.alaydriem.amml.launcher/hub/password";
    pub const CONTROLS_USER: &'static str = "com.alaydriem.amml.launcher/controls/password";
    pub const PLUGIN_USER: &'static str = "hub";

    /// Reads the agent entry from the given store. Any failure gives `None`.
    pub fn read(store: &Arc<CredentialStore>) -> Option<GateState> {
        Self::read_user(store, Self::USER)
    }

    /// Reads the entry of `user` from the given store. Any failure gives `None`.
    pub fn read_user(store: &Arc<CredentialStore>, user: &str) -> Option<GateState> {
        let entry = store.build(Self::SERVICE, user, None).ok()?;
        let text = entry.get_password().ok()?;
        serde_json::from_str::<GateState>(&text).ok()
    }
}
