use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use amml_hub_protocol::{ControlState, Forwarded, HubHello, MemberRef, RegisterRequest, ReplyPost, StatePost};
use reqwest::StatusCode;
use tokio_util::sync::CancellationToken;

use super::{CallPool, MemberRoute, PostOutcome, StateLoop};
use crate::node::{ExclusiveListener, HubRole, InstanceId, LinkEnd, LocalNode, NodeRunner, RoleCell};

// A member's connection to the hub: the handshake, the registration, the long poll for calls and the heartbeat.
// The heartbeat also notices a new catalog version of the local node and registers again with the new catalog. The
// control states go to the hub in a `StateLoop`.
// A hub that does not answer a heartbeat for `STALL_AFTER` is stalled; while stalled the link tries the bind each
// heartbeat and takes the port when the stalled process lets it go.
pub struct MemberLink<L: LocalNode> {
    client: reqwest::Client,
    base: String,
    hub_port: u16,
    runner: Arc<NodeRunner<L>>,
    id: InstanceId,
    role: Arc<RoleCell>,
    cancel: CancellationToken,
    pool: CallPool,
    registrations: AtomicU64,
}

impl<L: LocalNode> MemberLink<L> {
    pub const HEARTBEAT: Duration = Duration::from_secs(1);
    pub const STALL_AFTER: Duration = Duration::from_secs(5);
    pub const HELLO_WAIT: Duration = Duration::from_secs(2);
    pub const CALL_WAIT: Duration = Duration::from_secs(5);
    // longer than the poll wait of the hub
    pub const POLL_TIMEOUT: Duration = Duration::from_secs(30);
    // between a refused registration and the next try
    pub const RETRY: Duration = Duration::from_secs(2);

    pub fn new(
        client: reqwest::Client,
        hub_port: u16,
        runner: Arc<NodeRunner<L>>,
        id: InstanceId,
        role: Arc<RoleCell>,
        cancel: CancellationToken,
    ) -> Self {
        let base = format!("http://127.0.0.1:{hub_port}");
        let (pool, registrations) = (CallPool::new(), AtomicU64::new(0));
        Self { client, base, hub_port, runner, id, role, cancel, pool, registrations }
    }

    // the client the links use: no proxy, the hub is on loopback. reqwest panics instead of failing when the build
    // needs a crypto provider that nobody installed, so the panic is turned into the error too.
    pub fn client() -> Result<reqwest::Client, String> {
        match std::panic::catch_unwind(|| reqwest::Client::builder().no_proxy().build()) {
            Ok(Ok(client)) => Ok(client),
            Ok(Err(error)) => Err(error.to_string()),
            Err(_) => Err("the http client needs a crypto provider and none is installed".to_owned()),
        }
    }

    // one connection to the hub, from the handshake until it ends
    pub async fn run(&self) -> LinkEnd {
        if let Err(end) = self.hello().await {
            return end;
        }
        let version = match self.register().await {
            Ok(version) => version,
            Err(end) => return end,
        };
        self.role.set(HubRole::Member);
        let states = StateLoop::new(Arc::clone(&self.runner));
        let end = tokio::select! {
            end = self.poll_loop() => end,
            end = self.heartbeat_loop(version) => end,
            never = states.run(&self.registrations, |states| self.post_states(states)) => match never {},
            _ = self.cancel.cancelled() => {
                self.unregister().await;
                LinkEnd::Stopped
            }
        };
        self.role.set(HubRole::Off);
        end
    }

    // Ok for an amml hub of this protocol. A complete HTTP reply of any other kind is `Foreign`; no answer (refused
    // or timed out) is `Lost`; a broken answer (a reset, or bytes that are not HTTP) is `Garbled`, which a hub that
    // shuts down also gives
    async fn hello(&self) -> Result<(), LinkEnd> {
        let sent = self.client.get(self.url(MemberRoute::HELLO)).timeout(Self::HELLO_WAIT).send().await;
        let response = match sent {
            Ok(response) => response,
            Err(error) if error.is_connect() || error.is_timeout() => return Err(LinkEnd::Lost),
            Err(_) => return Err(LinkEnd::Garbled),
        };
        let status = response.status();
        let body = match response.bytes().await {
            Ok(body) => body,
            Err(error) if error.is_timeout() => return Err(LinkEnd::Lost),
            Err(_) => return Err(LinkEnd::Garbled),
        };
        let ours =
            status == StatusCode::OK && serde_json::from_slice::<HubHello>(&body).is_ok_and(|hello| hello.is_ours());
        if ours { Ok(()) } else { Err(LinkEnd::Foreign) }
    }

    // registers the local catalog; gives the catalog version it was read at
    async fn register(&self) -> Result<u64, LinkEnd> {
        let version = self.runner.version().await.unwrap_or(0);
        let request =
            RegisterRequest { id: self.id.to_string(), pid: std::process::id(), catalog: self.runner.catalog().await };
        let sent = self.post(MemberRoute::REGISTER, &request, Self::CALL_WAIT).await;
        match sent {
            Ok(response) if response.status() == StatusCode::OK => {
                self.registrations.fetch_add(1, Ordering::Relaxed);
                Ok(version)
            }
            Ok(response) if response.status() == StatusCode::CONFLICT => Err(LinkEnd::Taken),
            Ok(response) => {
                curia::warn!("the hub refused the registration", { status: response.status().as_u16() });
                Err(LinkEnd::Refused)
            }
            Err(_) => Err(LinkEnd::Lost),
        }
    }

    async fn poll_loop(&self) -> LinkEnd {
        let url = self.url(MemberRoute::POLL);
        loop {
            let sent =
                self.client.get(&url).query(&[("id", self.id.as_str())]).timeout(Self::POLL_TIMEOUT).send().await;
            let response = match sent {
                Ok(response) => response,
                Err(error) if error.is_timeout() => continue,
                Err(_) => return LinkEnd::Lost,
            };
            match response.status() {
                StatusCode::OK => {
                    let Ok(body) = response.bytes().await else {
                        return LinkEnd::Lost;
                    };
                    let Ok(forwarded) = serde_json::from_slice::<Forwarded>(&body) else {
                        continue;
                    };
                    let (client, url, id) = (self.client.clone(), self.url(MemberRoute::REPLY), self.id.to_string());
                    self.pool.spawn(Arc::clone(&self.runner), forwarded, move |call, reply| async move {
                        let post = ReplyPost { id, call, reply };
                        let sent = Self::send_json(&client, &url, &post, Self::CALL_WAIT).await;
                        let status = match &sent {
                            Ok(response) if response.status() == StatusCode::NO_CONTENT => return,
                            Ok(response) => response.status().as_u16(),
                            Err(_) => 0,
                        };
                        curia::warn!("the hub did not take the reply of a call", { call: call, status: status });
                    });
                }
                StatusCode::NO_CONTENT => {}
                _ => return LinkEnd::Lost,
            }
        }
    }

    async fn heartbeat_loop(&self, registered: u64) -> LinkEnd {
        let member = MemberRef { id: self.id.to_string() };
        let mut version = registered;
        let mut answered = Instant::now();
        let mut ticker = tokio::time::interval(Self::HEARTBEAT);
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            ticker.tick().await;
            match self.post(MemberRoute::HEARTBEAT, &member, Self::HEARTBEAT).await {
                Ok(response) if response.status() == StatusCode::NO_CONTENT => {
                    answered = Instant::now();
                    self.role.set(HubRole::Member);
                    if let Some(current) = self.runner.version().await.filter(|current| *current != version) {
                        match self.register().await {
                            Ok(_) => version = current,
                            Err(end) => return end,
                        }
                    }
                }
                Ok(response) if response.status() == StatusCode::NOT_FOUND => return LinkEnd::Lost,
                Ok(_) => {}
                Err(error) if error.is_connect() => return LinkEnd::Lost,
                Err(_) => {}
            }
            if answered.elapsed() >= Self::STALL_AFTER {
                if self.role.get() != HubRole::Stalled {
                    curia::warn!("the hub stopped answering; it is marked stalled", { port: self.hub_port });
                }
                self.role.set(HubRole::Stalled);
                if let Ok(listener) = ExclusiveListener::bind(self.hub_port) {
                    return LinkEnd::TakeOver(listener);
                }
            }
        }
    }

    // `404` is a hub without the state route, or one that does not know this member
    async fn post_states(&self, states: Vec<ControlState>) -> PostOutcome {
        let post = StatePost { id: self.id.to_string(), states };
        match self.post(MemberRoute::STATE, &post, Self::CALL_WAIT).await {
            Ok(response) if response.status() == StatusCode::NO_CONTENT => PostOutcome::Sent,
            Ok(response) if response.status() == StatusCode::NOT_FOUND => PostOutcome::NoRoute,
            Ok(response) if response.status().is_client_error() => PostOutcome::Refused(response.status().as_u16()),
            Ok(_) | Err(_) => PostOutcome::Failed,
        }
    }

    async fn unregister(&self) {
        let member = MemberRef { id: self.id.to_string() };
        let _ = self.post(MemberRoute::UNREGISTER, &member, Duration::from_millis(500)).await;
    }

    async fn post<T: serde::Serialize>(
        &self,
        path: &str,
        body: &T,
        wait: Duration,
    ) -> Result<reqwest::Response, reqwest::Error> {
        Self::send_json(&self.client, &self.url(path), body, wait).await
    }

    async fn send_json<T: serde::Serialize>(
        client: &reqwest::Client,
        url: &str,
        body: &T,
        wait: Duration,
    ) -> Result<reqwest::Response, reqwest::Error> {
        let text = serde_json::to_string(body).unwrap_or_default();
        client.post(url).header(reqwest::header::CONTENT_TYPE, "application/json").body(text).timeout(wait).send().await
    }

    fn url(&self, path: &str) -> String {
        format!("{}{path}", self.base)
    }
}
