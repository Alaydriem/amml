use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use amml_hub_protocol::{CallFailure, CallReply, CallRequest, Forwarded};
use tokio::sync::oneshot;

use super::{MemberRegistry, PendingGuard};
use crate::node::InstanceId;

// Sends a call to a named member and awaits its reply, until the deadline of the call. At most `PENDING_CAPACITY`
// calls wait for a reply at once; one past it is refused as busy. A call leaves the pending map when its reply comes
// or its deadline passes; a reply that comes later is dropped.
#[derive(Debug)]
pub struct Forwarder {
    registry: Arc<MemberRegistry>,
    // each pending call with the member it was sent to
    pending: Mutex<HashMap<u64, (InstanceId, oneshot::Sender<CallReply>)>>,
    next: AtomicU64,
}

impl Forwarder {
    pub const PENDING_CAPACITY: usize = 256;

    pub fn new(registry: Arc<MemberRegistry>) -> Self {
        Self { registry, pending: Mutex::new(HashMap::new()), next: AtomicU64::new(Self::first_call()) }
    }

    // a random first call number, so a late reply from an earlier hub is unlikely to match a call of this one
    fn first_call() -> u64 {
        let mut bytes = [0u8; 8];
        match getrandom::fill(&mut bytes) {
            Ok(()) => u64::from_le_bytes(bytes) >> 1,
            Err(_) => Self::now_ms(),
        }
    }

    pub fn new_shared(registry: Arc<MemberRegistry>) -> Arc<Self> {
        Arc::new(Self::new(registry))
    }

    pub fn registry(&self) -> &Arc<MemberRegistry> {
        &self.registry
    }

    // milliseconds since the Unix epoch, the clock of `CallRequest::deadline_ms`
    pub fn now_ms() -> u64 {
        SystemTime::now().duration_since(UNIX_EPOCH).map(|elapsed| elapsed.as_millis() as u64).unwrap_or(0)
    }

    // queues `request` for member `id` and waits for the reply, until `request.deadline_ms`
    pub async fn send(&self, id: &InstanceId, request: CallRequest) -> CallReply {
        let wait = Duration::from_millis(request.deadline_ms.saturating_sub(Self::now_ms()));
        let call = self.next.fetch_add(1, Ordering::Relaxed);
        let (sender, receiver) = oneshot::channel();
        {
            let mut pending = self.lock();
            if pending.len() >= Self::PENDING_CAPACITY {
                return CallReply::Failed(CallFailure::Busy);
            }
            pending.insert(call, (id.clone(), sender));
        }
        let _guard = PendingGuard::new(self, call);
        if let Err(failure) = self.registry.submit(id, Forwarded { call, request }) {
            return CallReply::Failed(failure);
        }
        match tokio::time::timeout(wait, receiver).await {
            Ok(Ok(reply)) => reply,
            Ok(Err(_)) => CallReply::Failed(CallFailure::Closed),
            Err(_) => CallReply::Failed(CallFailure::Timeout),
        }
    }

    // hands the reply to the waiting `send`; false when no call `call` waits (it timed out) or the call was sent to a
    // member other than `member`
    pub fn complete(&self, call: u64, member: &InstanceId, reply: CallReply) -> bool {
        let mut pending = self.lock();
        if pending.get(&call).is_none_or(|(target, _)| target != member) {
            return false;
        }
        match pending.remove(&call) {
            Some((_, sender)) => sender.send(reply).is_ok(),
            None => false,
        }
    }

    // the number of calls that wait for a reply
    pub fn pending(&self) -> usize {
        self.lock().len()
    }

    pub(crate) fn forget(&self, call: u64) {
        self.lock().remove(&call);
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<u64, (InstanceId, oneshot::Sender<CallReply>)>> {
        self.pending.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}
