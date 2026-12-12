use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio_util::sync::CancellationToken;

use super::{
    ExclusiveListener, HubConfig, HubRole, InstanceId, Jitter, LinkEnd, LocalNode, NodeRunner, RoleCell, ServeFn,
};
use crate::members::{Forwarder, LocalMember, MemberInfo, MemberLink, MemberRegistry};

// The task of one hub node: holds the hub port and serves, or links to the hub as a member, and takes the port over
// when the hub goes. Ends when the node stops. When the hub answers that another process has its instance id, the
// node takes the id with its process id after it for the rest of its life, with one warning. What the hub serves is
// the `ServeFn` it is given.
pub struct HubSupervisor<L: LocalNode> {
    port: u16,
    runner: Arc<NodeRunner<L>>,
    id: InstanceId,
    role: Arc<RoleCell>,
    serving: Arc<Mutex<Option<Arc<Forwarder>>>>,
    serve: ServeFn,
    cancel: CancellationToken,
    // None when the client could not be built; the node can still be hub, but it cannot join one
    client: Option<reqwest::Client>,
}

impl<L: LocalNode> HubSupervisor<L> {
    // how often the hub drops silent members and looks for a new catalog of its own node
    pub const PRUNE_EVERY: Duration = Duration::from_secs(1);
    // broken answers in a row before the program on the port is taken as not a hub; a hub that shuts down gives one
    // or two
    pub const GARBLED_LIMIT: u32 = 10;

    pub fn new(
        config: HubConfig,
        local: Arc<L>,
        id: InstanceId,
        role: Arc<RoleCell>,
        serving: Arc<Mutex<Option<Arc<Forwarder>>>>,
        serve: ServeFn,
        cancel: CancellationToken,
    ) -> Self {
        let client = match MemberLink::<L>::client() {
            Ok(client) => Some(client),
            Err(error) => {
                curia::error!("the hub client could not be built; this instance cannot join a hub", {
                    error: error
                });
                None
            }
        };
        Self { port: config.port, runner: NodeRunner::new_shared(local), id, role, serving, serve, cancel, client }
    }

    // `first` is the listener when the bind in `HubNode::start` won the port
    pub async fn run(mut self, first: Option<TcpListener>) {
        let mut listener = first;
        let mut garbled = 0u32;
        let mut renamed = false;
        while !self.cancel.is_cancelled() {
            let bound = listener.take().or_else(|| ExclusiveListener::bind(self.port).ok());
            if let Some(bound) = bound {
                self.serve(bound).await;
                break;
            }
            let Some(client) = self.client.clone() else {
                self.role.set(HubRole::Off);
                self.cancel.cancelled().await;
                break;
            };
            let link = MemberLink::new(
                client,
                self.port,
                Arc::clone(&self.runner),
                self.id.clone(),
                Arc::clone(&self.role),
                self.cancel.clone(),
            );
            let end = link.run().await;
            garbled = if matches!(end, LinkEnd::Garbled) { garbled + 1 } else { 0 };
            match end {
                LinkEnd::Lost => self.pause(Jitter::wait()).await,
                LinkEnd::Garbled if garbled < Self::GARBLED_LIMIT => self.pause(Jitter::wait()).await,
                LinkEnd::Taken if !renamed => {
                    let distinct = self.id.with_pid(std::process::id());
                    curia::warn!("another process uses this instance id; this node registers under a distinct id", {
                        id: self.id.to_string(),
                        distinct: distinct.to_string()
                    });
                    self.id = distinct;
                    renamed = true;
                }
                LinkEnd::Taken | LinkEnd::Refused => self.pause(MemberLink::<L>::RETRY).await,
                LinkEnd::Foreign | LinkEnd::Garbled => {
                    self.role.set(HubRole::Off);
                    curia::error!(
                        "the program on the hub port is not an amml hub; the hub stays off. Free the port or change the hub port",
                        { port: self.port, broken_answers: garbled }
                    );
                    self.cancel.cancelled().await;
                    break;
                }
                LinkEnd::Stopped => break,
                LinkEnd::TakeOver(taken) => listener = Some(taken),
            }
        }
        self.role.set(HubRole::Off);
    }

    async fn serve(&self, listener: TcpListener) {
        let registry = MemberRegistry::new_shared();
        let forwarder = Forwarder::new_shared(Arc::clone(&registry));
        let own = MemberInfo::new(self.id.clone(), std::process::id(), true, self.runner.catalog().await);
        let version = self.runner.version().await.unwrap_or(0);
        if let Err(error) = registry.register(own) {
            curia::error!("the hub could not register its own instance", { error: error.to_string() });
        }
        let server = match self.serve.start(listener, Arc::clone(&forwarder), self.cancel.child_token()) {
            Ok(server) => server,
            Err(error) => {
                curia::error!("the hub could not serve", { port: self.port, error: error.to_string() });
                self.role.set(HubRole::Off);
                self.cancel.cancelled().await;
                return;
            }
        };
        tokio::spawn(LocalMember::run(
            Arc::clone(&self.runner),
            self.id.clone(),
            Arc::clone(&forwarder),
            self.cancel.child_token(),
        ));
        let upkeep = Self::upkeep(
            Arc::clone(&registry),
            Arc::clone(&self.runner),
            self.id.clone(),
            version,
            self.cancel.child_token(),
        );
        tokio::spawn(upkeep);
        self.set_serving(Some(Arc::clone(&forwarder)));
        self.role.set(HubRole::Hub);
        curia::info!("this instance is the hub", { port: self.port, instance: self.id.to_string() });
        self.cancel.cancelled().await;
        self.set_serving(None);
        server.stop().await;
    }

    // drops the members that stopped answering, and copies a new catalog of the hub's own node into its entry
    async fn upkeep(
        registry: Arc<MemberRegistry>,
        runner: Arc<NodeRunner<L>>,
        id: InstanceId,
        registered: u64,
        cancel: CancellationToken,
    ) {
        let mut version = registered;
        let mut ticker = tokio::time::interval(Self::PRUNE_EVERY);
        loop {
            tokio::select! {
                _ = cancel.cancelled() => return,
                _ = ticker.tick() => {
                    for gone in registry.prune(MemberRegistry::STALE) {
                        curia::info!("a member stopped answering and was dropped", { instance: gone.to_string() });
                    }
                    if let Some(current) = runner.version().await.filter(|current| *current != version) {
                        registry.set_catalog(&id, runner.catalog().await);
                        version = current;
                    }
                }
            }
        }
    }

    async fn pause(&self, wait: Duration) {
        tokio::select! {
            _ = self.cancel.cancelled() => {}
            _ = tokio::time::sleep(wait) => {}
        }
    }

    fn set_serving(&self, forwarder: Option<Arc<Forwarder>>) {
        *self.serving.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = forwarder;
    }
}
