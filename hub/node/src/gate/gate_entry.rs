use std::sync::Arc;

use keyring_core::CredentialStore;

use super::GateState;

/// The keyring entry that holds the agent access switch and secret.
pub struct GateEntry;

impl GateEntry {
    pub const SERVICE: &'static str = "com.alaydriem.amml.launcher";
    pub const USER: &'static str = "com.alaydriem.amml.launcher/hub/password";
    pub const PLUGIN_USER: &'static str = "hub";

    /// Reads the entry from the given store. Any failure gives `None`.
    pub fn read(store: &Arc<CredentialStore>) -> Option<GateState> {
        let entry = store.build(Self::SERVICE, Self::USER, None).ok()?;
        let text = entry.get_password().ok()?;
        serde_json::from_str::<GateState>(&text).ok()
    }
}
