//! `GateGuard`: agent paths answer 503 while agent access is off and 403 without the bearer; members, and the pages
//! while access is on, need no bearer; a mod never sees the bearer; a hub of the old protocol is not joined.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use amml_hub::HubRole;
use axum::http::StatusCode;
use serde_json::Value;

use crate::support::{CryptoProvider, Eventually, FakeNode, FreePort, Harness, SideServer};

async fn problem(response: reqwest::Response) -> (u16, Value) {
    assert_eq!(
        response.headers().get("content-type").map(|value| value.to_str().unwrap()),
        Some("application/problem+json")
    );
    let status = response.status().as_u16();
    (status, serde_json::from_str(&response.text().await.unwrap()).unwrap())
}

fn url(hub: &Harness, path: &str) -> String {
    format!("http://127.0.0.1:{}{path}", hub.port())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn mcp_is_503_when_off() {
    let hub = Harness::start(FakeNode::plain()).await;
    hub.set_gate(false, Harness::SECRET);

    let response = CryptoProvider::client().get(url(&hub, "/mcp")).bearer_auth(Harness::SECRET).send().await.unwrap();

    let (status, body) = problem(response).await;
    assert_eq!(status, 503);
    assert_eq!(body["title"], "Agent access is off");
    assert_eq!(body["detail"], "Turn on agent access in the AMML Launcher.");
    assert!(hub.try_client().await.is_err(), "an MCP client got in while access was off");
    hub.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn mcp_is_403_without_bearer() {
    let hub = Harness::start(FakeNode::plain()).await;
    let http = CryptoProvider::client();

    let missing = http.get(url(&hub, "/mcp")).send().await.unwrap();
    assert!(missing.headers().get("www-authenticate").is_none());
    let (status, body) = problem(missing).await;
    assert_eq!((status, body["title"].as_str()), (403, Some("Not paired")));
    assert_eq!(body["detail"], "Pair this agent again from the AMML Launcher.");

    let wrong = http.get(url(&hub, "/mcp")).bearer_auth("wrong").send().await.unwrap();
    assert!(wrong.headers().get("www-authenticate").is_none());
    assert_eq!(wrong.status().as_u16(), 403);
    hub.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn mcp_initialize_passes_with_bearer() {
    let hub = Harness::start(FakeNode::plain()).await;

    let client = hub.client().await;

    let tools = client.list_all_tools().await.expect("tools");
    assert!(tools.iter().any(|tool| tool.name == "fake_ping"));
    hub.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn mod_route_is_gated() {
    let hub = Harness::start(FakeNode::with_route(5_000, Duration::ZERO)).await;
    let http = CryptoProvider::client();
    let target = url(&hub, "/mods/fake/echo");

    let unpaired = http.post(&target).send().await.unwrap();
    assert_eq!(problem(unpaired).await.1["title"], "Not paired");
    assert!(hub.fake.calls().is_empty(), "the route ran without a bearer");

    hub.set_gate(false, Harness::SECRET);
    let off = http.post(&target).bearer_auth(Harness::SECRET).send().await.unwrap();
    assert_eq!(problem(off).await.1["title"], "Agent access is off");
    assert!(hub.fake.calls().is_empty(), "the route ran while access was off");

    hub.set_gate(true, Harness::SECRET);
    let paired = http.post(&target).bearer_auth(Harness::SECRET).send().await.unwrap();
    assert_eq!(paired.status(), StatusCode::OK);
    hub.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn member_routes_work_when_off() {
    let hub = Harness::start(FakeNode::plain()).await;
    hub.set_gate(false, Harness::SECRET);

    let member = hub.join("beta", Arc::new(FakeNode::plain())).await;

    let hello = CryptoProvider::client().get(url(&hub, "/member/hello")).send().await.unwrap();
    assert_eq!(hello.status().as_u16(), 200);
    Harness::stop_node(member).await;
    hub.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn docs_open_without_bearer_when_on_and_503_when_off() {
    let hub = Harness::start(FakeNode::with_route(5_000, Duration::ZERO)).await;
    let http = CryptoProvider::client();

    for path in ["/docs", "/openapi.json"] {
        let open = http.get(url(&hub, path)).send().await.unwrap();
        assert_eq!(open.status().as_u16(), 200, "{path} while on");
    }

    hub.set_gate(false, Harness::SECRET);
    for path in ["/docs", "/openapi.json"] {
        let closed = http.get(url(&hub, path)).send().await.unwrap();
        let (status, body) = problem(closed).await;
        assert_eq!((status, body["title"].as_str()), (503, Some("Agent access is off")), "{path} while off");
    }

    hub.set_gate(true, "");
    let empty = http.get(url(&hub, "/docs")).send().await.unwrap();
    assert_eq!(empty.status().as_u16(), 503, "an empty secret keeps the pages closed");
    hub.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn mod_route_never_sees_authorization() {
    let hub = Harness::start(FakeNode::with_route(5_000, Duration::ZERO)).await;

    let sent = CryptoProvider::client()
        .post(url(&hub, "/mods/fake/echo"))
        .bearer_auth(Harness::SECRET)
        .header("X-Custom", "yes")
        .send()
        .await
        .unwrap();

    assert_eq!(sent.status(), StatusCode::OK);
    let headers = hub.fake.route_requests().remove(0).headers;
    assert!(headers.iter().any(|(name, _)| name == "x-custom"), "{headers:?}");
    assert!(headers.iter().all(|(name, _)| !name.eq_ignore_ascii_case("authorization")), "{headers:?}");
    hub.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn member_with_protocol_1_is_refused() {
    let port = FreePort::pick();
    let hits = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&hits);
    let old = axum::Router::new().fallback(move || {
        let counted = Arc::clone(&counted);
        async move {
            counted.fetch_add(1, Ordering::SeqCst);
            (StatusCode::OK, r#"{"server":"amml-hub","protocol":1}"#)
        }
    });
    let server = SideServer::start(port, old);

    let node = Harness::node(port, "beta", Arc::new(FakeNode::plain()));

    assert!(Eventually::wait(Harness::WAIT, || hits.load(Ordering::SeqCst) >= 1).await, "the node never asked");
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(node.role(), HubRole::Off, "a hub of protocol 1 was joined");
    Harness::stop_node(node).await;
    server.stop();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_unknown_path_is_404_with_the_gate_on_and_no_bearer() {
    let hub = Harness::start(FakeNode::plain()).await;

    let response = CryptoProvider::client().get(url(&hub, "/foo")).send().await.unwrap();

    assert_eq!(response.status().as_u16(), 404);
    hub.stop().await;
}
