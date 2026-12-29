use super::AccessError;
use amml_hub::{GateEntry, GateState};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use keyring_core::Entry;

/// One access switch and its secret, in the keyring entry that a hub gate reads.
pub struct AccessStore {
    user: &'static str,
}

impl AccessStore {
    const SECRET_BYTES: usize = 32;

    pub fn new(user: &'static str) -> AccessStore {
        AccessStore { user }
    }

    // a value the launcher cannot read counts as no entry, so the next write replaces it
    pub fn state(&self) -> Result<Option<GateState>, AccessError> {
        match self.read() {
            Err(AccessError::Unreadable) => Ok(None),
            other => other,
        }
    }

    /// Turns access on or off. The first time it turns on, the secret is made. Off keeps the secret.
    pub fn set_enabled(&self, on: bool) -> Result<Option<GateState>, AccessError> {
        let state = match self.state()? {
            Some(state) if !state.secret.is_empty() => GateState { enabled: on, secret: state.secret },
            _ if on => GateState { enabled: true, secret: Self::new_secret()? },
            other => return Ok(other),
        };
        self.write(&state)?;
        Ok(Some(state))
    }

    /// Replaces the secret and keeps the switch as it is.
    pub fn rotate(&self) -> Result<GateState, AccessError> {
        let enabled = self.state()?.is_some_and(|state| state.enabled);
        let state = GateState { enabled, secret: Self::new_secret()? };
        self.write(&state)?;
        Ok(state)
    }

    fn entry(&self) -> Result<Entry, AccessError> {
        Entry::new(GateEntry::SERVICE, self.user).map_err(|_| AccessError::Keyring)
    }

    fn read(&self) -> Result<Option<GateState>, AccessError> {
        match self.entry()?.get_password() {
            Ok(text) => serde_json::from_str(&text).map(Some).map_err(|_| AccessError::Unreadable),
            Err(keyring_core::Error::NoEntry) => Ok(None),
            Err(_) => Err(AccessError::Keyring),
        }
    }

    fn write(&self, state: &GateState) -> Result<(), AccessError> {
        let text = serde_json::to_string(state).map_err(|_| AccessError::Unreadable)?;
        self.entry()?.set_password(&text).map_err(|_| AccessError::Keyring)
    }

    fn new_secret() -> Result<String, AccessError> {
        let mut bytes = [0u8; Self::SECRET_BYTES];
        getrandom::fill(&mut bytes).map_err(|_| AccessError::Random)?;
        Ok(URL_SAFE_NO_PAD.encode(bytes))
    }
}
