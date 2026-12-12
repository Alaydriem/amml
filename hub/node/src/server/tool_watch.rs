use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::watch;
use tokio_util::sync::CancellationToken;

use super::ToolOffers;
use crate::members::MemberRegistry;

// Watches the union of tool names of all instances. A session subscribes and learns when it changes.
#[derive(Debug)]
pub struct ToolWatch {
    sender: Arc<watch::Sender<Vec<String>>>,
}

impl ToolWatch {
    // how often the registry is read; members check their catalog about once a second
    pub const POLL: Duration = Duration::from_millis(200);
    // the most refused tool names remembered for the one warning each gets
    pub const MAX_WARNED: usize = 256;

    // the watch task runs until `stop` is cancelled. Must run inside a tokio runtime
    pub fn start(registry: Arc<MemberRegistry>, stop: CancellationToken) -> Self {
        let (sender, _) = watch::channel(ToolOffers::from_registry(&registry).names());
        let sender = Arc::new(sender);
        let task = Arc::clone(&sender);
        tokio::spawn(async move {
            let mut tick = tokio::time::interval(Self::POLL);
            let mut warned: HashSet<String> = HashSet::new();
            loop {
                tokio::select! {
                    _ = stop.cancelled() => break,
                    _ = tick.tick() => {
                        let offers = ToolOffers::from_registry(&registry);
                        let names = offers.names();
                        warned.retain(|name| offers.refusal(name).is_some());
                        for (name, reason) in offers.refused() {
                            if warned.len() < Self::MAX_WARNED && warned.insert(name.clone()) {
                                curia::warn!("a tool is left out of the hub tool list", { tool: name.as_str(), reason: reason.as_str() });
                            }
                        }
                        task.send_if_modified(|current| {
                            if *current == names {
                                false
                            } else {
                                *current = names;
                                true
                            }
                        });
                    }
                }
            }
        });
        Self { sender }
    }

    // a receiver that has seen the names of now: it reports only later changes
    pub fn subscribe(&self) -> watch::Receiver<Vec<String>> {
        self.sender.subscribe()
    }
}
