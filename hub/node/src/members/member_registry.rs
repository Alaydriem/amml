use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use tokio::sync::mpsc::error::TrySendError;
use tokio::sync::watch;

use amml_hub_protocol::{CallFailure, ControlGroup, ControlState, Forwarded, NodeCatalog};

use super::{ControlBounds, Forwarder, MemberControls, MemberEntry, MemberInfo, PollGuard};
use crate::errors::RegistryError;
use crate::node::InstanceId;

// The instances the hub serves, the hub itself among them. At most `CAPACITY` members: a new id past it is refused,
// nothing is evicted to make room. A member leaves when it unregisters, when its poll connection closes, or when it
// is not heard from for `STALE`. Each member has a command queue of `QUEUE`; a command past it is refused as busy.
// Of its control states at most `MAX_STATES` are kept, each with a text of at most `MAX_TEXT_CHARS`. Its controls and
// states are also cut to the `ControlBounds`. The control groups are kept apart from the catalog of the member, so
// `get` and `list` give a catalog with none; `groups` and `controls` share them.
#[derive(Debug, Default)]
pub struct MemberRegistry {
    members: Mutex<HashMap<InstanceId, MemberEntry>>,
    generation: AtomicU64,
    // counts up on every change of a member, its catalog or its states
    changes: watch::Sender<u64>,
}

impl MemberRegistry {
    pub const CAPACITY: usize = 64;
    pub const QUEUE: usize = 16;
    pub const MAX_STATES: usize = 1024;
    pub const MAX_TEXT_CHARS: usize = 64;
    // a member is dropped when its heartbeats (every second) and polls stop for this long
    pub const STALE: Duration = Duration::from_secs(5);

    pub fn new() -> Self {
        Self::default()
    }

    pub fn new_shared() -> Arc<Self> {
        Arc::new(Self::new())
    }

    // adds the member, or replaces a remote member of the same id and process (it reconnected). Refused past
    // `CAPACITY`, for the id of the hub's own instance, and for the id of a remote member of another process (two
    // games started from one instance folder); a member that stops is pruned after `STALE`, which frees its id
    pub fn register(&self, mut info: MemberInfo) -> Result<(), RegistryError> {
        let cut = ControlBounds::cut_groups(&mut info.catalog.controls);
        let groups = Arc::new(std::mem::take(&mut info.catalog.controls));
        let mut members = self.lock();
        match members.get(&info.id) {
            Some(existing) if !info.local && (existing.info.local || existing.info.pid != info.pid) => {
                return Err(RegistryError::Taken(info.id.to_string()));
            }
            Some(_) => {}
            None if members.len() >= Self::CAPACITY => return Err(RegistryError::Full(Self::CAPACITY)),
            None => {}
        }
        let generation = self.generation.fetch_add(1, Ordering::Relaxed) + 1;
        let mut entry = MemberEntry::new(info, Self::QUEUE, generation);
        entry.groups = groups;
        // the same process that registers again keeps its states, so they do not go empty until it sends them
        if let Some(old) = members.remove(&entry.info.id).filter(|old| old.info.pid == entry.info.pid) {
            entry.states = old.states;
            entry.cut_logged = old.cut_logged;
        }
        if cut {
            Self::log_cut(&mut entry);
        }
        members.insert(entry.info.id.clone(), entry);
        self.raise();
        Ok(())
    }

    // replaces the catalog of a member in place, keeping its queue; false when it is not registered
    pub fn set_catalog(&self, id: &InstanceId, mut catalog: NodeCatalog) -> bool {
        let cut = ControlBounds::cut_groups(&mut catalog.controls);
        let groups = Arc::new(std::mem::take(&mut catalog.controls));
        match self.lock().get_mut(id) {
            Some(entry) => {
                if cut {
                    Self::log_cut(entry);
                }
                entry.info.catalog = catalog;
                entry.groups = groups;
                self.raise();
                true
            }
            None => false,
        }
    }

    // removes a remote member; the hub's own instance stays
    pub fn unregister(&self, id: &InstanceId) -> bool {
        let mut members = self.lock();
        if members.get(id).is_some_and(|entry| !entry.info.local) {
            members.remove(id);
            self.raise();
            return true;
        }
        false
    }

    // replaces the states of a member, cut to the bounds; false when it is not registered. The same states again are
    // no change
    pub fn set_states(&self, id: &InstanceId, mut states: Vec<ControlState>) -> bool {
        let mut cut = ControlBounds::cut_states(&mut states);
        cut |= states.len() > Self::MAX_STATES;
        states.truncate(Self::MAX_STATES);
        for text in states.iter_mut().filter_map(|state| state.text.as_mut()) {
            if let Some((end, _)) = text.char_indices().nth(Self::MAX_TEXT_CHARS) {
                text.truncate(end);
            }
        }
        let mut members = self.lock();
        let Some(entry) = members.get_mut(id) else {
            return false;
        };
        if cut {
            Self::log_cut(entry);
        }
        if entry.states != states {
            entry.states = states;
            self.raise();
        }
        true
    }

    // empty for a member that is not registered
    pub fn states(&self, id: &InstanceId) -> Vec<ControlState> {
        self.lock().get(id).map(|entry| entry.states.clone()).unwrap_or_default()
    }

    // every instance that has a control group, sorted by id
    pub fn controls(&self) -> Vec<MemberControls> {
        let mut list: Vec<MemberControls> = self
            .lock()
            .values()
            .filter(|entry| !entry.groups.is_empty())
            .map(|entry| MemberControls {
                id: entry.info.id.clone(),
                groups: Arc::clone(&entry.groups),
                states: entry.states.clone(),
            })
            .collect();
        list.sort_by(|left, right| left.id.cmp(&right.id));
        list
    }

    // empty for a member that is not registered
    pub fn groups(&self, id: &InstanceId) -> Arc<Vec<ControlGroup>> {
        self.lock().get(id).map(|entry| Arc::clone(&entry.groups)).unwrap_or_default()
    }

    // moves on every change of a member, its catalog or its states
    pub fn changes(&self) -> watch::Receiver<u64> {
        self.changes.subscribe()
    }

    // notes that the member was heard from; false when it is not registered
    pub fn touch(&self, id: &InstanceId) -> bool {
        match self.lock().get_mut(id) {
            Some(entry) => {
                entry.seen = Instant::now();
                true
            }
            None => false,
        }
    }

    pub fn get(&self, id: &InstanceId) -> Option<MemberInfo> {
        self.lock().get(id).map(|entry| entry.info.clone())
    }

    // every member, sorted by id
    pub fn list(&self) -> Vec<MemberInfo> {
        let mut list: Vec<MemberInfo> = self.lock().values().map(|entry| entry.info.clone()).collect();
        list.sort_by(|left, right| left.id.cmp(&right.id));
        list
    }

    pub fn ids(&self) -> Vec<String> {
        self.list().into_iter().map(|info| info.id.to_string()).collect()
    }

    pub fn len(&self) -> usize {
        self.lock().len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    // queues a command for the member; `Busy` when its queue is full
    pub fn submit(&self, id: &InstanceId, forwarded: Forwarded) -> Result<(), CallFailure> {
        let sender = match self.lock().get(id) {
            Some(entry) => entry.sender.clone(),
            None => return Err(CallFailure::NotFound),
        };
        sender.try_send(forwarded).map_err(|error| match error {
            TrySendError::Full(_) => CallFailure::Busy,
            TrySendError::Closed(_) => CallFailure::NotFound,
        })
    }

    // the next command for the member, waiting up to `wait`; None when none came. A command past its deadline is
    // dropped, not given. A poll dropped before it ends
    // drops the member: its connection closed
    pub async fn next(self: &Arc<Self>, id: &InstanceId, wait: Duration) -> Result<Option<Forwarded>, CallFailure> {
        let (generation, receiver) = {
            let mut members = self.lock();
            let Some(entry) = members.get_mut(id) else {
                return Err(CallFailure::NotFound);
            };
            entry.seen = Instant::now();
            entry.polls += 1;
            (entry.generation, Arc::clone(&entry.receiver))
        };
        let mut guard = PollGuard::new(Arc::clone(self), id.clone(), generation);
        let taken = tokio::time::timeout(wait, async {
            let mut queue = receiver.lock().await;
            loop {
                match queue.recv().await {
                    Some(forwarded) if forwarded.request.deadline_ms <= Forwarder::now_ms() => {}
                    taken => return taken,
                }
            }
        })
        .await;
        guard.finish();
        self.touch(id);
        Ok(taken.ok().flatten())
    }

    // the ids of the members with a poll open now, sorted
    pub fn polling(&self) -> Vec<String> {
        let mut ids: Vec<String> =
            self.lock().values().filter(|entry| entry.polls > 0).map(|entry| entry.info.id.to_string()).collect();
        ids.sort();
        ids
    }

    pub(crate) fn poll_ended(&self, id: &InstanceId, generation: u64) {
        if let Some(entry) = self.lock().get_mut(id).filter(|entry| entry.generation == generation) {
            entry.polls = entry.polls.saturating_sub(1);
        }
    }

    // drops a remote member whose poll connection closed, unless it registered again since
    pub fn connection_closed(&self, id: &InstanceId, generation: u64) {
        let mut members = self.lock();
        if members.get(id).is_some_and(|entry| entry.generation == generation && !entry.info.local) {
            members.remove(id);
            self.raise();
        }
    }

    // drops the remote members not heard from for `stale`; returns their ids
    pub fn prune(&self, stale: Duration) -> Vec<InstanceId> {
        let mut members = self.lock();
        let gone: Vec<InstanceId> = members
            .values()
            .filter(|entry| !entry.info.local && entry.seen.elapsed() >= stale)
            .map(|entry| entry.info.id.clone())
            .collect();
        for id in &gone {
            members.remove(id);
        }
        if !gone.is_empty() {
            self.raise();
        }
        gone
    }

    fn log_cut(entry: &mut MemberEntry) {
        if !entry.cut_logged {
            entry.cut_logged = true;
            curia::warn!("controls past a bound were dropped", { instance: entry.info.id.to_string() });
        }
    }

    fn raise(&self) {
        self.changes.send_modify(|count| *count = count.wrapping_add(1));
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<InstanceId, MemberEntry>> {
        self.members.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}
