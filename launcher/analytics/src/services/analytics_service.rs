use crate::{
    AnalyticsError, AnalyticsState, AnalyticsStore, CommonProperties, InstallIdentity, PostHogClient, UsageEvent,
};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

// Queues usage events and sends them. Does nothing without a client or while switched off.
pub struct AnalyticsService {
    client: Option<Arc<PostHogClient>>,
    store: AnalyticsStore,
    state: Mutex<AnalyticsState>,
    identity: InstallIdentity,
    session_id: String,
    common: CommonProperties,
    queue: Mutex<VecDeque<UsageEvent>>,
    enabled: AtomicBool,
    started: Instant,
}

impl AnalyticsService {
    pub const MAX_QUEUE: usize = 1000;

    pub fn new(
        client: Option<PostHogClient>,
        store: AnalyticsStore,
        settings_existed: bool,
        today: &str,
        common: CommonProperties,
    ) -> AnalyticsService {
        let mut state = store.load();
        let identity = InstallIdentity::resolve(&state, settings_existed, today);
        if state.install_id.is_none() || state.install_date.is_none() {
            state.install_id = Some(identity.id.clone());
            state.install_date = Some(identity.install_date.clone());
            Self::save(&store, &state);
        }
        AnalyticsService {
            client: client.map(Arc::new),
            store,
            enabled: AtomicBool::new(state.enabled),
            state: Mutex::new(state),
            identity,
            session_id: uuid::Uuid::new_v4().to_string(),
            common,
            queue: Mutex::new(VecDeque::new()),
            started: Instant::now(),
        }
    }

    pub fn new_shared(
        client: Option<PostHogClient>,
        store: AnalyticsStore,
        settings_existed: bool,
        today: &str,
        common: CommonProperties,
    ) -> Arc<AnalyticsService> {
        Arc::new(Self::new(client, store, settings_existed, today, common))
    }

    pub fn identity(&self) -> &InstallIdentity {
        &self.identity
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled.load(Ordering::SeqCst)
    }

    pub fn queued(&self) -> usize {
        Self::locked(&self.queue).len()
    }

    pub fn session_seconds(&self) -> u64 {
        self.started.elapsed().as_secs()
    }

    pub fn track(&self, event: UsageEvent) {
        if self.client.is_none() || !self.is_enabled() {
            return;
        }
        let mut queue = Self::locked(&self.queue);
        if queue.len() >= Self::MAX_QUEUE {
            queue.pop_front();
        }
        queue.push_back(event);
    }

    // Sends the queue. A switched-off service clears it instead, so nothing tracked during the switch-off leaves.
    pub fn flush(&self) {
        if !self.is_enabled() {
            Self::locked(&self.queue).clear();
            return;
        }
        self.send_queued();
    }

    // Like `flush`, but waits at most `limit`. A send that runs longer ends with the process.
    pub fn flush_within(&self, limit: Duration) {
        if !self.is_enabled() {
            Self::locked(&self.queue).clear();
            return;
        }
        let Some(client) = self.client.clone() else {
            return;
        };
        let events: Vec<UsageEvent> = Self::locked(&self.queue).drain(..).collect();
        if events.is_empty() {
            return;
        }
        let identity = self.identity.clone();
        let session_id = self.session_id.clone();
        let common = self.common.clone();
        let (done, finished) = mpsc::channel();
        let spawned = std::thread::Builder::new().name("analytics-flush".into()).spawn(move || {
            client.send(&events, &identity, &session_id, &common);
            let _ = done.send(());
        });
        if spawned.is_ok() {
            let _ = finished.recv_timeout(limit);
        }
    }

    // The queue is drained under the lock; the posts happen after it is released.
    fn send_queued(&self) {
        let Some(client) = &self.client else {
            return;
        };
        let events: Vec<UsageEvent> = Self::locked(&self.queue).drain(..).collect();
        if events.is_empty() {
            return;
        }
        client.send(&events, &self.identity, &self.session_id, &self.common);
    }

    // Turning off sends the toggle event before the flag drops, so nothing is queued after it.
    pub fn set_enabled(&self, on: bool) -> Result<(), AnalyticsError> {
        let toggle = UsageEvent::new("analytics_toggled").with("enabled", on);
        if on {
            self.enabled.store(true, Ordering::SeqCst);
            self.track(toggle);
        } else {
            self.track(toggle);
            self.send_queued();
            self.enabled.store(false, Ordering::SeqCst);
            Self::locked(&self.queue).clear();
        }
        let mut state = Self::locked(&self.state);
        state.enabled = on;
        self.store.save(&state)
    }

    // Always records `current` as the last version. Gives the upgrade event when there is one.
    pub fn launcher_upgrade(&self, current: &str, settings_existed: bool) -> Option<UsageEvent> {
        let mut state = Self::locked(&self.state);
        let from = match state.last_version.as_deref() {
            Some(last) if last == current => None,
            Some(last) => Some(last.to_string()),
            None if settings_existed => Some("unknown".to_string()),
            None => None,
        };
        state.last_version = Some(current.to_string());
        Self::save(&self.store, &state);
        from.map(|from| UsageEvent::new("launcher_updated").with("from_version", from).with("to_version", current))
    }

    fn save(store: &AnalyticsStore, state: &AnalyticsState) {
        if let Err(error) = store.save(state) {
            curia::warn!("the analytics file was not saved", { error: error.to_string() });
        }
    }

    // A poisoned lock still holds usable data.
    fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
        mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}
