use std::sync::Arc;
use std::sync::atomic::AtomicU64;

use tokio_util::sync::CancellationToken;

use super::{CallPool, Forwarder, MemberRegistry, MemberRoute, PostOutcome, StateLoop};
use crate::node::{InstanceId, LocalNode, NodeRunner};

// The hub's own instance as a member: takes its calls from the registry queue and runs them on the local node, and
// puts the control states of the node into the registry, with no HTTP between.
pub struct LocalMember;

impl LocalMember {
    pub async fn run<L: LocalNode>(
        runner: Arc<NodeRunner<L>>,
        id: InstanceId,
        forwarder: Arc<Forwarder>,
        cancel: CancellationToken,
    ) {
        let registry = Arc::clone(forwarder.registry());
        let states = StateLoop::new(Arc::clone(&runner));
        // the hub registers its own instance once
        let registrations = AtomicU64::new(0);
        let deliver = |list| {
            registry.set_states(&id, list);
            std::future::ready(PostOutcome::Sent)
        };
        tokio::select! {
            _ = cancel.cancelled() => {}
            _ = Self::calls(runner, &id, &registry, &forwarder) => {}
            never = states.run(&registrations, deliver) => match never {},
        }
    }

    // ends when the registry no longer holds the member
    async fn calls<L: LocalNode>(
        runner: Arc<NodeRunner<L>>,
        id: &InstanceId,
        registry: &Arc<MemberRegistry>,
        forwarder: &Arc<Forwarder>,
    ) {
        let pool = CallPool::new();
        let member = id.clone();
        loop {
            match registry.next(id, MemberRoute::POLL_WAIT).await {
                Ok(Some(forwarded)) => {
                    let (answering, member) = (Arc::clone(forwarder), member.clone());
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
