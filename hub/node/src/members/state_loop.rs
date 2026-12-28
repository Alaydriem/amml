use std::convert::Infallible;
use std::future::Future;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use amml_hub_protocol::ControlState;
use tokio::time::Instant;

use super::PostOutcome;

use crate::node::{LocalNode, NodeRunner};

// Sends the control states of the local node to the hub: the full list when their version changed, and again after
// each new registration.
pub struct StateLoop<L: LocalNode> {
    runner: Arc<NodeRunner<L>>,
}

impl<L: LocalNode> StateLoop<L> {
    // how often the version of the states is read
    pub const POLL: Duration = Duration::from_millis(100);
    // before a list that the hub refused is sent again
    pub const REFUSED_WAIT: Duration = Duration::from_secs(5);

    pub fn new(runner: Arc<NodeRunner<L>>) -> Self {
        Self { runner }
    }

    // never ends. `registrations` moves on each new registration. `deliver` says what became of each list
    pub async fn run<D, F>(&self, registrations: &AtomicU64, mut deliver: D) -> Infallible
    where
        D: FnMut(Vec<ControlState>) -> F,
        F: Future<Output = PostOutcome>,
    {
        let mut registration = registrations.load(Ordering::Relaxed);
        let mut sent = None;
        let mut no_route = false;
        let mut wait_until = None;
        let mut refusal_logged = false;
        let mut ticker = tokio::time::interval(Self::POLL);
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            ticker.tick().await;
            let current = registrations.load(Ordering::Relaxed);
            if current != registration {
                registration = current;
                sent = None;
                no_route = false;
                wait_until = None;
            }
            if no_route || wait_until.is_some_and(|until| Instant::now() < until) {
                continue;
            }
            let Some(version) = self.runner.control_version().await.filter(|version| sent != Some(*version)) else {
                continue;
            };
            // a node that panics here is not asked again until its version moves
            let Some(states) = self.runner.control_states().await else {
                sent = Some(version);
                continue;
            };
            match deliver(states).await {
                PostOutcome::Sent => sent = Some(version),
                PostOutcome::Failed => {}
                PostOutcome::Refused(status) => {
                    wait_until = Some(Instant::now() + Self::REFUSED_WAIT);
                    if !refusal_logged {
                        refusal_logged = true;
                        curia::warn!("the hub refused the control states", { status: status });
                    }
                }
                PostOutcome::NoRoute => no_route = true,
            }
        }
    }
}
