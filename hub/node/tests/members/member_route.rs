//! `MemberRoute`: a reply as large as a call may be reaches the caller through the member reply route.

use std::sync::Arc;

use crate::support::{FakeNode, Harness};
use amml_hub::{Forwarder, InstanceId};
use amml_hub_protocol::{
    BodyEncoding, CallBody, CallReply, CallRequest, Limits, RouteMethod, RouteReply, RouteRequest,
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
