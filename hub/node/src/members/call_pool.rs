use std::future::Future;
use std::sync::Arc;

use amml_hub_protocol::{CallFailure, CallReply, Forwarded};
use tokio::sync::Semaphore;

use super::Forwarder;
use crate::node::{LocalNode, NodeRunner};

// Runs the calls a member takes from the hub, each in its own task, so one slow call does not hold the others. At most
// `MAX_CONCURRENT` calls run at once; a call past it is answered `Busy` without running. A call whose deadline has
// passed is dropped: nobody waits for its reply.
pub struct CallPool {
    permits: Arc<Semaphore>,
}

impl CallPool {
    pub const MAX_CONCURRENT: usize = 16;

    pub fn new() -> Self {
        Self { permits: Arc::new(Semaphore::new(Self::MAX_CONCURRENT)) }
    }

    // starts the call and returns at once; `deliver` gets the call number and its reply when it is done. Must run
    // inside a tokio runtime
    pub fn spawn<L, D, F>(&self, runner: Arc<NodeRunner<L>>, forwarded: Forwarded, deliver: D)
    where
        L: LocalNode,
        D: FnOnce(u64, CallReply) -> F + Send + 'static,
        F: Future<Output = ()> + Send + 'static,
    {
        let Forwarded { call, request } = forwarded;
        if request.deadline_ms <= Forwarder::now_ms() {
            return;
        }
        let permit = Arc::clone(&self.permits).try_acquire_owned().ok();
        tokio::spawn(async move {
            let reply = match permit {
                Some(permit) => {
                    let reply = runner.call(request).await;
                    drop(permit);
                    reply
                }
                None => CallReply::Failed(CallFailure::Busy),
            };
            deliver(call, reply).await;
        });
    }
}

impl Default for CallPool {
    fn default() -> Self {
        Self::new()
    }
}
