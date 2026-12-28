use std::net::Ipv4Addr;
use std::sync::Arc;
use std::time::Duration;

use amml_hub::{ControlsRoute, ControlsTiming, Forwarder, MemberInfo, MemberRegistry};
use amml_hub_protocol::NodeCatalog;
use tokio_util::sync::CancellationToken;

use super::{CryptoProvider, Harness};
use crate::support::ControlsClient;

// The controls route alone on a free port, with the given times, over a registry that the test fills.
pub struct ControlsServer {
    pub registry: Arc<MemberRegistry>,
    port: u16,
    stop: CancellationToken,
}

impl ControlsServer {
    pub async fn start(timing: ControlsTiming) -> Self {
        CryptoProvider::install();
        let store = Harness::enabled_store();
        Harness::write_controls(&store, true, Harness::CONTROLS_SECRET);
        let registry = MemberRegistry::new_shared();
        let stop = CancellationToken::new();
        let forwarder = Forwarder::new_shared(Arc::clone(&registry));
        let gate = Harness::controls_gate(&store);
        let route = ControlsRoute::new_shared(forwarder, Some(gate), timing, stop.clone());
        let listener = tokio::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let router = ControlsRoute::router(route);
        tokio::spawn(async move { axum::serve(listener, router).await });
        Self { registry, port, stop }
    }

    pub async fn connect(&self) -> Result<ControlsClient, u16> {
        ControlsClient::connect(self.port, Harness::CONTROLS_SECRET).await
    }

    // true once a new client gets a place, within `limit`
    pub async fn has_room_within(&self, limit: Duration, mut meanwhile: impl FnMut()) -> bool {
        let start = tokio::time::Instant::now();
        while start.elapsed() < limit {
            meanwhile();
            if self.connect().await.is_ok() {
                return true;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        false
    }

    pub fn register(&self, id: &str, catalog: NodeCatalog) {
        let info = MemberInfo::new(amml_hub::InstanceId::new(id), 1, true, catalog);
        self.registry.register(info).unwrap();
    }
}

impl Drop for ControlsServer {
    fn drop(&mut self) {
        self.stop.cancel();
    }
}
