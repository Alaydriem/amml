use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use keyring_core::CredentialStore;
use subtle::ConstantTimeEq;

use super::{GateEntry, GateState, GateVerdict};

type Cached = Option<(Instant, Option<GateState>)>;

/// Decides each request from one keyring entry: the agent entry, or the controls entry. It fails closed.
pub struct HubGate {
    store: Option<Arc<CredentialStore>>,
    user: &'static str,
    cache_for: Duration,
    cache: Mutex<Cached>,
}

impl HubGate {
    pub const CACHE_FOR: Duration = Duration::from_secs(2);

    pub fn new(store: Arc<CredentialStore>, cache_for: Duration) -> HubGate {
        HubGate { store: Some(store), user: GateEntry::USER, cache_for, cache: Mutex::new(None) }
    }

    /// The gate of `/controls`, on the controls entry of `store`.
    pub fn controls(store: Arc<CredentialStore>, cache_for: Duration) -> HubGate {
        HubGate { store: Some(store), user: GateEntry::CONTROLS_USER, cache_for, cache: Mutex::new(None) }
    }

    pub fn new_shared(store: Arc<CredentialStore>, cache_for: Duration) -> Arc<HubGate> {
        Arc::new(Self::new(store, cache_for))
    }

    /// The gate on the Windows credential store. When the store cannot open, the gate reads as off.
    pub fn windows_shared() -> Arc<HubGate> {
        Arc::new(Self::on_windows_store(GateEntry::USER))
    }

    /// The controls gate on the Windows credential store. When the store cannot open, the gate reads as off.
    pub fn controls_shared() -> Arc<HubGate> {
        Arc::new(Self::on_windows_store(GateEntry::CONTROLS_USER))
    }

    fn on_windows_store(user: &'static str) -> HubGate {
        HubGate { store: Self::open_windows_store(), user, cache_for: Self::CACHE_FOR, cache: Mutex::new(None) }
    }

    #[cfg(windows)]
    fn open_windows_store() -> Option<Arc<CredentialStore>> {
        let store = windows_native_keyring_store::Store::new().ok()?;
        Some(store)
    }

    #[cfg(not(windows))]
    fn open_windows_store() -> Option<Arc<CredentialStore>> {
        None
    }

    pub fn verdict(&self, authorization: Option<&str>) -> GateVerdict {
        let Some(state) = self.state() else {
            return GateVerdict::Off;
        };
        if !state.enabled || state.secret.is_empty() {
            return GateVerdict::Off;
        }
        match Self::bearer_token(authorization) {
            Some(token) if bool::from(token.as_bytes().ct_eq(state.secret.as_bytes())) => GateVerdict::Pass,
            _ => GateVerdict::NotPaired,
        }
    }

    /// True when this gate's access is on, by the same rule as `verdict`. Used by the pages that run nothing.
    pub fn docs_open(&self) -> bool {
        self.state().is_some_and(|state| state.enabled && !state.secret.is_empty())
    }

    // the keyring read runs outside the lock: the lock only guards the cache
    fn state(&self) -> Option<GateState> {
        if let Some(hit) = self.cached() {
            return hit;
        }
        let state = self.store.as_ref().and_then(|store| GateEntry::read_user(store, self.user));
        if let Ok(mut cache) = self.cache.lock() {
            *cache = Some((Instant::now(), state.clone()));
        }
        state
    }

    // `Some` when the cache holds a read that is still fresh
    fn cached(&self) -> Option<Option<GateState>> {
        let cache = self.cache.lock().ok()?;
        let (read_at, state) = cache.as_ref()?;
        (read_at.elapsed() < self.cache_for).then(|| state.clone())
    }

    fn bearer_token(authorization: Option<&str>) -> Option<&str> {
        let (scheme, token) = authorization?.split_once(' ')?;
        scheme.eq_ignore_ascii_case("bearer").then_some(token)
    }
}
