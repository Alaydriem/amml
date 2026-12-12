//! `HubServer`: the port is freed on stop, and the guard covers the MCP route and the member routes.

use std::net::{Ipv4Addr, TcpListener};
use std::sync::Arc;

use amml_hub::{Forwarder, HubConfig, HubServer, HubSessions, MemberRegistry};
use reqwest::header::{HOST, ORIGIN};

use crate::support::{CryptoProvider, FakeNode, FreePort, Harness};

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn stop_frees_the_port() {
    let port = FreePort::pick();
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port)).unwrap();
    let forwarder = Forwarder::new_shared(MemberRegistry::new_shared());
    let server = HubServer::start(listener, forwarder, HubConfig::new(port), Harness::gate(&Harness::enabled_store()))
        .expect("server starts");
    assert_eq!(server.local_addr().port(), port);

    server.stop().await;

    TcpListener::bind((Ipv4Addr::LOCALHOST, port)).expect("the port is free again");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn stop_frees_the_port_while_a_client_session_is_open() {
    let hub = Harness::start(FakeNode::plain()).await;
    let client = hub.client().await;
    let port = hub.port();

    hub.stop().await;

    assert!(
        crate::support::Eventually::wait(Harness::WAIT, || TcpListener::bind((Ipv4Addr::LOCALHOST, port)).is_ok())
            .await,
        "the port stayed bound"
    );
    drop(client);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_page_of_another_site_cannot_reach_any_route() {
    let hub = Harness::start(FakeNode::plain()).await;
    let http = CryptoProvider::client();
    let base = format!("http://127.0.0.1:{}", hub.port());

    for path in ["/mcp", "/member/hello"] {
        let refused = http.get(format!("{base}{path}")).header(ORIGIN, "https://evil.example").send().await.unwrap();
        assert_eq!(refused.status().as_u16(), 403, "{path}");
    }
    let local = http.get(format!("{base}/member/hello")).header(ORIGIN, "http://localhost:5173").send().await.unwrap();
    assert_eq!(local.status().as_u16(), 200);

    hub.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_rebinding_host_name_cannot_reach_any_route() {
    let hub = Harness::start(FakeNode::plain()).await;
    let http = CryptoProvider::client();
    let base = format!("http://127.0.0.1:{}", hub.port());

    for path in ["/mcp", "/member/hello"] {
        let refused = http.get(format!("{base}{path}")).header(HOST, "rebind.example").send().await.unwrap();
        assert_eq!(refused.status().as_u16(), 403, "{path}");
    }
    let by_name = http
        .get(format!("{base}/member/hello"))
        .header(HOST, format!("localhost:{}", hub.port()))
        .send()
        .await
        .unwrap();
    assert_eq!(by_name.status().as_u16(), 200);

    let _unused = Arc::clone(&hub.fake);
    hub.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_session_past_the_cap_is_refused_and_the_others_keep_working() {
    let hub = Harness::start(FakeNode::plain()).await;
    let mut clients = Vec::new();
    for _ in 0..HubSessions::MAX_SESSIONS {
        clients.push(hub.try_client().await.expect("a session under the cap"));
    }

    assert!(hub.try_client().await.is_err(), "the session past the cap was accepted");
    let tools = clients[0].list_all_tools().await.expect("an open session still lists tools");
    assert!(tools.iter().any(|tool| tool.name == "fake_ping"));

    let closed = clients.pop().expect("a client");
    let _ = closed.cancel().await;
    let mut reopened = false;
    for _ in 0..100 {
        if let Ok(client) = hub.try_client().await {
            clients.push(client);
            reopened = true;
            break;
        }
        tokio::time::sleep(crate::support::Eventually::STEP).await;
    }
    assert!(reopened, "closing a session did not make room");
    hub.stop().await;
}
