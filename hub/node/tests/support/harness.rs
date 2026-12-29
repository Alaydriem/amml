use std::sync::Arc;
use std::time::Duration;

use amml_hub::{GateEntry, HubConfig, HubGate, HubNode, HubRole, HubServer, InstanceId};
use keyring_core::api::CredentialStoreApi;
use keyring_core::mock::Store;
use keyring_core::{CredentialStore, Entry};
use rmcp::model::{CallToolRequestParams, CallToolResult};
use rmcp::service::RunningService;
use rmcp::transport::StreamableHttpClientTransport;
use rmcp::transport::streamable_http_client::StreamableHttpClientTransportConfig;
use rmcp::{ClientHandler, RoleClient, ServiceExt};
use serde_json::Value;

use super::{CryptoProvider, Eventually, FakeNode, FreePort};

// A hub node on a free loopback port over a `FakeNode`. More nodes can join it with `join`. The agent gate of the hub
// reads a mock keyring entry that starts switched on with the secret `SECRET`; its clients send that secret.
pub struct Harness {
    pub fake: Arc<FakeNode>,
    pub node: Option<HubNode>,
    store: Arc<Store>,
    port: u16,
}

impl Harness {
    pub const HUB_ID: &'static str = "alpha";
    pub const WAIT: Duration = Duration::from_secs(10);
    pub const SECRET: &'static str = "test-secret";
    pub const CONTROLS_SECRET: &'static str = "controls-secret";

    // must be called inside a multi-thread tokio runtime
    pub async fn start(fake: FakeNode) -> Self {
        let port = FreePort::pick();
        let fake = Arc::new(fake);
        let store = Self::enabled_store();
        let node = Self::node_with_store(port, Self::HUB_ID, Arc::clone(&fake), &store);
        let serving = Eventually::wait(Self::WAIT, || node.role() == HubRole::Hub && node.forwarder().is_some()).await;
        assert!(serving, "the node did not become hub");
        Self { fake, node: Some(node), store, port }
    }

    // a mock keyring store whose gate entry is switched on with `SECRET`
    pub fn enabled_store() -> Arc<Store> {
        let store = Store::new().expect("mock store");
        Self::write_entry(&store, true, Self::SECRET);
        store
    }

    // a gate over `store` that reads the entry on every request
    pub fn gate(store: &Arc<Store>) -> Arc<HubGate> {
        let store: Arc<CredentialStore> = store.clone();
        HubGate::new_shared(store, Duration::ZERO)
    }

    // a controls gate over `store` that reads the entry on every request
    pub fn controls_gate(store: &Arc<Store>) -> Arc<HubGate> {
        let store: Arc<CredentialStore> = store.clone();
        Arc::new(HubGate::controls(store, Duration::ZERO))
    }

    // switches controls access on or off and sets the secret of the hub node that `start` made
    pub fn set_controls(&self, enabled: bool, secret: &str) {
        Self::write_controls(&self.store, enabled, secret);
    }

    pub fn write_controls(store: &Arc<Store>, enabled: bool, secret: &str) {
        let entry = store.build(GateEntry::SERVICE, GateEntry::CONTROLS_USER, None).expect("controls entry");
        entry.set_password(&format!(r#"{{"enabled": {enabled}, "secret": "{secret}"}}"#)).expect("write entry");
    }

    fn write_entry(store: &Arc<Store>, enabled: bool, secret: &str) {
        let entry = store.build(GateEntry::SERVICE, GateEntry::USER, None).expect("gate entry");
        entry.set_password(&format!(r#"{{"enabled": {enabled}, "secret": "{secret}"}}"#)).expect("write entry");
    }

    // the gate entry of the hub node that `start` made
    pub fn gate_store(&self) -> Entry {
        self.store.build(GateEntry::SERVICE, GateEntry::USER, None).expect("gate entry")
    }

    // switches agent access on or off and sets the secret of the hub node that `start` made
    pub fn set_gate(&self, enabled: bool, secret: &str) {
        Self::write_entry(&self.store, enabled, secret);
    }

    // a node with id `id` on `port`, with a gate that is on
    pub fn node(port: u16, id: &str, fake: Arc<FakeNode>) -> HubNode {
        Self::node_with_store(port, id, fake, &Self::enabled_store())
    }

    // a node with id `id` on `port` whose gate reads `store`
    pub fn node_with_store(port: u16, id: &str, fake: Arc<FakeNode>, store: &Arc<Store>) -> HubNode {
        CryptoProvider::install();
        let config = HubConfig::new(port);
        HubNode::start_with(
            &tokio::runtime::Handle::current(),
            config,
            fake,
            InstanceId::new(id),
            HubServer::serve_fn_with_controls(config, Self::gate(store), Self::controls_gate(store)),
        )
    }

    // another node on the hub port; returns once the hub lists it
    pub async fn join(&self, id: &str, fake: Arc<FakeNode>) -> HubNode {
        let node = Self::node_with_store(self.port, id, fake, &self.store);
        let hub = self.node.as_ref().expect("hub node");
        assert!(
            Eventually::wait(Self::WAIT, || hub.members().contains(&id.to_owned())).await,
            "{id} did not register: {:?}",
            hub.members()
        );
        node
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    pub fn url(&self) -> String {
        format!("http://127.0.0.1:{}/mcp", self.port)
    }

    // an MCP client of the hub that answers notifications with `handler`
    pub async fn client_with<H: ClientHandler>(&self, handler: H) -> RunningService<RoleClient, H> {
        let transport = StreamableHttpClientTransport::from_config(
            StreamableHttpClientTransportConfig::with_uri(self.url()).auth_header(Self::SECRET),
        );
        handler.serve(transport).await.expect("client connects")
    }

    // a client whose connection may fail
    pub async fn try_client(&self) -> Result<RunningService<RoleClient, ()>, String> {
        let transport = StreamableHttpClientTransport::from_config(
            StreamableHttpClientTransportConfig::with_uri(self.url()).auth_header(Self::SECRET),
        );
        ().serve(transport).await.map_err(|error| error.to_string())
    }

    pub async fn client(&self) -> RunningService<RoleClient, ()> {
        self.client_with(()).await
    }

    // one tool call on a fresh session
    pub async fn call(&self, name: &'static str, args: Value) -> CallToolResult {
        let client = self.client().await;
        let mut params = CallToolRequestParams::new(name);
        if let Value::Object(map) = args {
            params = params.with_arguments(map);
        }
        let result = client.call_tool(params).await.expect("tool call");
        let _ = client.cancel().await;
        result
    }

    // the text blocks of a tool result, joined
    pub fn text(result: &CallToolResult) -> String {
        result.content.iter().filter_map(|block| block.as_text()).map(|text| text.text.clone()).collect()
    }

    // stops a node off the runtime workers
    pub async fn stop_node(node: HubNode) {
        tokio::task::spawn_blocking(move || node.stop()).await.expect("stop");
    }

    pub async fn stop(mut self) {
        if let Some(node) = self.node.take() {
            Self::stop_node(node).await;
        }
    }
}
