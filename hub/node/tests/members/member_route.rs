//! `MemberRoute`: a reply as large as a call may be reaches the caller through the member reply route.

use std::sync::Arc;

use crate::support::{CryptoProvider, FakeNode, Harness};
use amml_hub::{Forwarder, InstanceId, MemberRoute};
use amml_hub_protocol::{
    BodyEncoding, CallBody, CallReply, CallRequest, ControlGroup, ControlKind, Limits, NodeCatalog, RegisterRequest,
    RouteMethod, RouteReply, RouteRequest,
};

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_reply_just_under_the_body_limit_reaches_the_caller() {
    let harness = Harness::start(FakeNode::plain()).await;
    let body = "a".repeat(Limits::MAX_BODY_BYTES - 16);
    let reply = RouteReply {
        status: 200,
        content_type: "text/plain".to_owned(),
        body: body.clone(),
        body_encoding: BodyEncoding::Utf8,
    };
    let member = Arc::new(FakeNode::with_route_reply("/echo", reply.clone()));
    let node = harness.join("beta", member).await;
    let forwarder = harness.node.as_ref().expect("hub node").forwarder().expect("the hub serves");
    let request = CallRequest {
        module: "fake".to_owned(),
        name: "/echo".to_owned(),
        body: CallBody::Route(RouteRequest {
            method: RouteMethod::Post,
            path: "/echo".to_owned(),
            query: String::new(),
            headers: Vec::new(),
            body: String::new(),
            body_encoding: BodyEncoding::Utf8,
        }),
        deadline_ms: Forwarder::now_ms() + 30_000,
    };

    let answer = forwarder.send(&InstanceId::new("beta"), request).await;

    assert_eq!(answer, CallReply::Route(reply));
    Harness::stop_node(node).await;
    harness.stop().await;
}

// The largest control list that is within the bounds, in the form that takes the most bytes: each character that may
// be any character is one that JSON writes as six.
struct LargestCatalog;

impl LargestCatalog {
    fn build() -> NodeCatalog {
        let text = |length: usize| "\u{1}".repeat(length);
        let mut icons = 1024 * 1024 / (8 * 1024);
        let mut groups = Vec::new();
        for group in 0..16 {
            let mut controls = Vec::new();
            for control in 0..64 {
                let id = format!("{group:02}{control:02}");
                let mut spec = FakeNode::spec(&format!("{id}{}", text(92)), ControlKind::Stepper);
                spec.label = text(96);
                spec.accent = Some("#FF8266".to_owned());
                if icons > 0 {
                    spec.icon = Some(text(8 * 1024));
                    icons -= 1;
                }
                controls.push(spec);
            }
            let (mod_id, name) = ("launcher".to_owned(), text(64));
            groups.push(ControlGroup { mod_id, name, icon_png: None, controls });
        }
        NodeCatalog { mods: FakeNode::catalog(&["fake_ping"]).mods, controls: groups }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_control_list_inside_the_bounds_is_not_refused() {
    let harness = Harness::start(FakeNode::plain()).await;
    let request = RegisterRequest { id: "beta".to_owned(), pid: 1, catalog: LargestCatalog::build() };

    let response = CryptoProvider::client()
        .post(format!("http://127.0.0.1:{}{}", harness.port(), MemberRoute::REGISTER))
        .header("content-type", "application/json")
        .body(serde_json::to_string(&request).unwrap())
        .send()
        .await
        .unwrap();

    assert_eq!(response.status().as_u16(), 200);
    harness.stop().await;
}
