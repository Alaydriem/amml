use std::sync::Arc;

use tokio_util::sync::CancellationToken;

use super::{CallPool, Forwarder, MemberRoute};
use crate::node::{InstanceId, LocalNode, NodeRunner};

// The hub's own instance as a member: takes its calls from the registry queue and runs them on the local node, with
// no HTTP between.
pub struct LocalMember;

impl LocalMember {
    pub async fn run<L: LocalNode>(
        runner: Arc<NodeRunner<L>>,
        id: InstanceId,
        forwarder: Arc<Forwarder>,
        cancel: CancellationToken,
    ) {
        let registry = Arc::clone(forwarder.registry());
        let pool = CallPool::new();
        let member = id.clone();
        loop {
            let next = tokio::select! {
                _ = cancel.cancelled() => return,
                next = registry.next(&id, MemberRoute::POLL_WAIT) => next,
            };
            match next {
                Ok(Some(forwarded)) => {
                    let (answering, member) = (Arc::clone(&forwarder), member.clone());
                    pool.spawn(Arc::clone(&runner), forwarded, move |call, reply| async move {
                        answering.complete(call, &member, reply);
                    });
                }
                Ok(None) => {}
                Err(_) => return,
            }
        }
    }
}
