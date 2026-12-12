use super::HubHost;
use amml_hub::HubRole;
use std::sync::Mutex;

// Holds the launcher's `HubHost` in Tauri's managed state until the app exits.
pub struct HubSlot {
    host: Mutex<Option<HubHost>>,
}

impl HubSlot {
    pub fn new(host: Option<HubHost>) -> Self {
        Self { host: Mutex::new(host) }
    }

    // the url and role of the host; None when it did not start or has stopped
    pub fn status(&self) -> Option<(String, HubRole)> {
        let guard = self.host.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.as_ref().map(|host| (host.url(), host.role()))
    }

    // stops the host, once
    pub fn stop(&self) {
        let host = self.host.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).take();
        if let Some(host) = host {
            host.stop();
        }
    }
}
