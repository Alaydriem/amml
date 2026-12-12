//! Routes: `/mods/<mod>/<path>` behaves as plain REST, and errors are problem details.

use std::sync::Arc;
use std::time::Duration;

use amml_hub_protocol::{BodyEncoding, Limits, RouteReply};
use reqwest::StatusCode;
use serde_json::Value;

use crate::support::{CryptoProvider, FakeNode, Harness};

struct Reply {
    status: StatusCode,
    instance: Option<String>,
    content_type: String,
    text: String,
    bytes: Vec<u8>,
}

impl Reply {
    fn problem(&self) -> Value {
        assert_eq!(self.content_type, "application/problem+json", "{}", self.text);
        let problem: Value = serde_json::from_str(&self.text).unwrap();
        assert_eq!(problem["status"], self.status.as_u16());
        problem
    }
}

async fn post(harness: &Harness, path: &str, instance: Option<&str>, body: Vec<u8>) -> Reply {
    let url = format!("http://127.0.0.1:{}{path}", harness.port());
    let mut request = CryptoProvider::client().post(url).bearer_auth(Harness::SECRET).body(body);
    if let Some(name) = instance {
        request = request.header("AMML-Instance", name);
    }
    let response = request.send().await.unwrap();
    let header = |name: &str| response.headers().get(name).map(|value| value.to_str().unwrap().to_owned());
    let instance = header("AMML-Instance");
    let content_type = header("Content-Type").unwrap_or_default();
    let status = response.status();
    let bytes = response.bytes().await.unwrap().to_vec();
    Reply { status, instance, content_type, text: String::from_utf8_lossy(&bytes).into_owned(), bytes }
}

#[tokio::test(flavor = "multi_thread")]
async fn route_reaches_named_instance_and_echoes_header() {
    let harness = Harness::start(FakeNode::with_route(5_000, Duration::ZERO)).await;
    let other = Arc::new(FakeNode::with_route(5_000, Duration::ZERO));
    let joined = harness.join("bravo", Arc::clone(&other)).await;

    let reply = post(&harness, "/mods/fake/echo", Some("bravo"), b"hello".to_vec()).await;

    assert_eq!(reply.status, StatusCode::OK);
    assert_eq!(reply.instance.as_deref(), Some("bravo"));
    assert_eq!(reply.text, "/echo hello");
    assert_eq!(other.calls(), vec!["/echo".to_owned()]);
    assert!(harness.fake.calls().is_empty());
    Harness::stop_node(joined).await;
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn route_with_one_instance_needs_no_header() {
    let harness = Harness::start(FakeNode::with_route(5_000, Duration::ZERO)).await;

    let reply = post(&harness, "/mods/fake/echo", None, b"x".to_vec()).await;

    assert_eq!(reply.status, StatusCode::OK);
    assert_eq!(reply.instance.as_deref(), Some(Harness::HUB_ID));
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn route_without_header_and_two_instances_is_400_problem() {
    let harness = Harness::start(FakeNode::with_route(5_000, Duration::ZERO)).await;
    let joined = harness.join("bravo", Arc::new(FakeNode::with_route(5_000, Duration::ZERO))).await;

    let reply = post(&harness, "/mods/fake/echo", None, Vec::new()).await;

    assert_eq!(reply.status, StatusCode::BAD_REQUEST);
    let detail = reply.problem()["detail"].as_str().unwrap().to_owned();
    assert!(detail.contains("alpha") && detail.contains("bravo"), "{detail}");
    Harness::stop_node(joined).await;
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn route_star_is_400() {
    let harness = Harness::start(FakeNode::with_route(5_000, Duration::ZERO)).await;

    let reply = post(&harness, "/mods/fake/echo", Some("*"), Vec::new()).await;

    assert_eq!(reply.status, StatusCode::BAD_REQUEST);
    reply.problem();
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn unknown_route_is_404_problem() {
    let harness = Harness::start(FakeNode::with_route(5_000, Duration::ZERO)).await;

    let unknown_route = post(&harness, "/mods/fake/nothing", None, Vec::new()).await;
    let unknown_mod = post(&harness, "/mods/nomod/echo", None, Vec::new()).await;
    let unknown_instance = post(&harness, "/mods/fake/echo", Some("zulu"), Vec::new()).await;

    for reply in [unknown_route, unknown_mod, unknown_instance] {
        assert_eq!(reply.status, StatusCode::NOT_FOUND);
        reply.problem();
    }
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn route_body_over_limit_is_413() {
    let harness = Harness::start(FakeNode::with_route(5_000, Duration::ZERO)).await;

    let reply = post(&harness, "/mods/fake/echo", None, vec![b'a'; Limits::MAX_BODY_BYTES + 1]).await;

    assert_eq!(reply.status, StatusCode::PAYLOAD_TOO_LARGE);
    reply.problem();
    assert!(harness.fake.calls().is_empty());
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn timeout_is_504() {
    let harness = Harness::start(FakeNode::with_route(200, Duration::from_millis(1_500))).await;

    let reply = post(&harness, "/mods/fake/echo", None, Vec::new()).await;

    assert_eq!(reply.status, StatusCode::GATEWAY_TIMEOUT);
    reply.problem();
    harness.stop().await;
}

fn answer(status: u16, content_type: &str, body: &str, body_encoding: BodyEncoding) -> RouteReply {
    RouteReply { status, content_type: content_type.to_owned(), body: body.to_owned(), body_encoding }
}

#[tokio::test(flavor = "multi_thread")]
async fn mod_reply_passes_through_with_status_and_content_type() {
    let reply = answer(201, "application/json", r#"{"id":7}"#, BodyEncoding::Utf8);
    let harness = Harness::start(FakeNode::with_route_reply("/echo", reply)).await;

    let reply = post(&harness, "/mods/fake/echo", None, Vec::new()).await;

    assert_eq!(reply.status, StatusCode::CREATED);
    assert_eq!(reply.content_type, "application/json");
    assert_eq!(reply.text, r#"{"id":7}"#);
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn binary_bodies_cross_as_base64_and_arrive_byte_equal() {
    let bytes: Vec<u8> = (0..=255u8).collect();
    let encoded = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, &bytes);
    let reply = answer(200, "application/octet-stream", &encoded, BodyEncoding::Base64);
    let node = FakeNode::with_route_reply("/echo", reply);
    let harness = Harness::start(node).await;

    let reply = post(&harness, "/mods/fake/echo", None, bytes.clone()).await;

    assert_eq!(reply.bytes, bytes);
    let received = harness.fake.route_requests();
    assert_eq!(received[0].body_encoding, BodyEncoding::Base64);
    assert_eq!(received[0].body, encoded);
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn mod_error_status_is_not_turned_into_a_hub_problem() {
    let reply = answer(500, "text/plain", "the mod broke", BodyEncoding::Utf8);
    let harness = Harness::start(FakeNode::with_route_reply("/echo", reply)).await;

    let reply = post(&harness, "/mods/fake/echo", None, Vec::new()).await;

    assert_eq!(reply.status, StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(reply.content_type, "text/plain");
    assert_eq!(reply.text, "the mod broke");
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn route_template_matches_a_path_with_a_value_and_the_query_goes_to_the_mod() {
    let reply = answer(200, "text/plain", "ok", BodyEncoding::Utf8);
    let harness = Harness::start(FakeNode::with_route_reply("/items/{id}", reply)).await;

    let reply = post(&harness, "/mods/fake/items/42?sort=asc&n=2", Some(Harness::HUB_ID), Vec::new()).await;

    assert_eq!(reply.status, StatusCode::OK);
    assert_eq!(harness.fake.calls(), vec!["/items/{id}".to_owned()]);
    let received = harness.fake.route_requests();
    assert_eq!(received[0].path, "/items/42");
    assert_eq!(received[0].query, "sort=asc&n=2");
    let other = post(&harness, "/mods/fake/items", None, Vec::new()).await;
    assert_eq!(other.status, StatusCode::NOT_FOUND);
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_instance_header_is_not_sent_to_the_mod() {
    let reply = answer(200, "text/plain", "ok", BodyEncoding::Utf8);
    let harness = Harness::start(FakeNode::with_route_reply("/echo", reply)).await;
    let url = format!("http://127.0.0.1:{}/mods/fake/echo", harness.port());

    let sent = CryptoProvider::client()
        .post(url)
        .bearer_auth(Harness::SECRET)
        .header("AMML-Instance", Harness::HUB_ID)
        .header("X-Custom", "yes")
        .send()
        .await
        .unwrap();

    assert_eq!(sent.status(), StatusCode::OK);
    let headers = harness.fake.route_requests().remove(0).headers;
    assert!(headers.iter().any(|(name, value)| name == "x-custom" && value == "yes"), "{headers:?}");
    assert!(headers.iter().all(|(name, _)| !name.eq_ignore_ascii_case("amml-instance")), "{headers:?}");
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_route_call_forwarded_to_a_member_carries_the_route_timeout() {
    let harness = Harness::start(FakeNode::plain()).await;
    let cases = [("short", 7_000u64, 7_000u64), ("long", 2_000_000, 900_000)];
    for (id, timeout_ms, wait_ms) in cases {
        let member = Arc::new(FakeNode::with_route(timeout_ms, Duration::ZERO));
        let joined = harness.join(id, Arc::clone(&member)).await;
        let before = amml_hub::Forwarder::now_ms();

        let reply = post(&harness, "/mods/fake/echo", Some(id), b"x".to_vec()).await;

        let after = amml_hub::Forwarder::now_ms();
        assert_eq!(reply.status, StatusCode::OK);
        let deadline = member.deadlines().pop().expect("the member got the call");
        assert!(
            deadline >= before + wait_ms && deadline <= after + wait_ms,
            "{id}: deadline {deadline} is not {wait_ms} ms after the call ({before}..{after})"
        );
        Harness::stop_node(joined).await;
    }
    harness.stop().await;
}
