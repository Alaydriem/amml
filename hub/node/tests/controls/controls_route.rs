//! Who may open `/controls`.

use std::net::{Ipv4Addr, TcpListener};
use std::sync::Arc;
use std::time::Duration;

use amml_hub::{ControlsRoute, ControlsTiming, HubConfig, HubNode, HubRole, HubServer, InstanceId};
use amml_hub_protocol::ControlKind;

use crate::support::{ControlsClient, ControlsServer, CryptoProvider, Eventually, FakeNode, FreePort, Harness};

const SECRET: &str = Harness::CONTROLS_SECRET;

struct Hub;

impl Hub {
    async fn with_controls() -> Harness {
        let harness = Harness::start(FakeNode::plain()).await;
        harness.set_controls(true, SECRET);
        harness
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_agent_secret_does_not_open_controls() {
    let harness = Hub::with_controls().await;

    assert_eq!(ControlsClient::connect(harness.port(), Harness::SECRET).await.unwrap_err(), 403);
    assert_eq!(ControlsClient::connect(harness.port(), "").await.unwrap_err(), 403);
    assert!(ControlsClient::connect(harness.port(), SECRET).await.is_ok());

    // and the controls secret does not open the agent routes
    let refused = CryptoProvider::client().post(harness.url()).bearer_auth(SECRET).send().await.unwrap();
    assert_eq!(refused.status().as_u16(), 403);
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn controls_off_gives_503() {
    let harness = Harness::start(FakeNode::plain()).await;

    assert_eq!(ControlsClient::connect(harness.port(), SECRET).await.unwrap_err(), 503, "no entry");
    harness.set_controls(false, SECRET);
    assert_eq!(ControlsClient::connect(harness.port(), SECRET).await.unwrap_err(), 503, "switched off");
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_server_with_no_controls_gate_answers_503_on_controls() {
    CryptoProvider::install();
    let port = FreePort::pick();
    let config = HubConfig::new(port);
    let node = HubNode::start_with(
        &tokio::runtime::Handle::current(),
        config,
        Arc::new(FakeNode::plain()),
        InstanceId::new("alpha"),
        HubServer::serve_fn(config, Harness::gate(&Harness::enabled_store())),
    );
    assert!(Eventually::wait(Harness::WAIT, || node.role() == HubRole::Hub && node.forwarder().is_some()).await);

    assert_eq!(ControlsClient::connect(port, SECRET).await.unwrap_err(), 503);
    Harness::stop_node(node).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn any_origin_is_refused_on_controls() {
    let harness = Hub::with_controls().await;

    for origin in ["https://evil.example", "http://localhost:5173", "http://127.0.0.1", "null"] {
        let refused = ControlsClient::connect_from(harness.port(), SECRET, Some(origin)).await;
        assert_eq!(refused.map(|_| ()), Err(403), "{origin}");
    }
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_ninth_client_gets_503() {
    let harness = Hub::with_controls().await;
    let mut clients = Vec::new();
    for _ in 0..ControlsRoute::MAX_CLIENTS {
        clients.push(ControlsClient::connect(harness.port(), SECRET).await.expect("a client under the bound"));
    }

    assert_eq!(ControlsClient::connect(harness.port(), SECRET).await.unwrap_err(), 503);

    drop(clients.pop());
    let mut reopened = false;
    for _ in 0..200 {
        if ControlsClient::connect(harness.port(), SECRET).await.is_ok() {
            reopened = true;
            break;
        }
        tokio::time::sleep(Eventually::STEP).await;
    }
    assert!(reopened, "closing a client did not make room");
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_client_that_answers_no_ping_gives_up_its_place() {
    let timing = ControlsTiming::new(Duration::from_millis(250), Duration::from_secs(10));
    let server = ControlsServer::start(timing).await;
    let mut alive = server.connect().await.unwrap();
    // these never read, so they answer no ping
    let mut silent = Vec::new();
    for _ in 1..ControlsRoute::MAX_CLIENTS {
        silent.push(server.connect().await.unwrap());
    }

    // the reading client lives through several silence limits
    assert!(!alive.closes_within(Duration::from_secs(2)).await, "a client that answers was closed");

    let mut again = Vec::new();
    for _ in 1..ControlsRoute::MAX_CLIENTS {
        again.push(server.connect().await.expect("a dead client still holds its place"));
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_controls_client_that_takes_no_messages_is_closed_after_the_send_wait() {
    // no ping comes due in this test, so only a send that does not finish can close a socket
    let timing = ControlsTiming::new(Duration::from_secs(60), Duration::from_millis(500));
    let server = ControlsServer::start(timing).await;
    server.register("alpha", FakeNode::controls(&[("record", ControlKind::Toggle)]));
    let mut silent = Vec::new();
    for _ in 0..ControlsRoute::MAX_CLIENTS {
        silent.push(server.connect().await.unwrap());
    }
    assert_eq!(server.connect().await.map(|_| ()), Err(503));

    // large states, changing, fill what the connection holds for a client that does not read
    let mod_id = "m".repeat(64);
    let id = InstanceId::new("alpha");
    let mut round = 0;
    let freed = server
        .has_room_within(Duration::from_secs(8), || {
            round += 1;
            let states = (0..1024)
                .map(|index| {
                    let mut state = FakeNode::state(&format!("{index:096}"), &round.to_string());
                    state.mod_id = mod_id.clone();
                    state
                })
                .collect();
            server.registry.set_states(&id, states);
        })
        .await;

    assert!(freed, "a client that does not read kept its place");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn switching_controls_off_closes_the_sockets() {
    let harness = Hub::with_controls().await;
    let mut client = ControlsClient::connect(harness.port(), SECRET).await.unwrap();

    harness.set_controls(false, SECRET);

    assert!(client.closes_within(Duration::from_secs(3)).await);
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_new_controls_secret_closes_the_sockets() {
    let harness = Hub::with_controls().await;
    let mut client = ControlsClient::connect(harness.port(), SECRET).await.unwrap();

    harness.set_controls(true, "another-secret");

    assert!(client.closes_within(Duration::from_secs(3)).await);
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn stopping_the_hub_closes_the_controls_sockets_and_frees_the_port() {
    let harness = Hub::with_controls().await;
    let port = harness.port();
    let mut reading = ControlsClient::connect(port, SECRET).await.unwrap();
    let silent = ControlsClient::connect(port, SECRET).await.unwrap();

    harness.stop().await;

    assert!(reading.closes_within(Duration::from_secs(3)).await);
    let free = Eventually::wait(Harness::WAIT, || TcpListener::bind((Ipv4Addr::LOCALHOST, port)).is_ok()).await;
    assert!(free, "the port stayed bound");
    drop(silent);
}
