//! Where a press of a `/controls` client goes, and what the client is told.

use std::sync::Arc;
use std::time::{Duration, Instant};

use amml_hub_protocol::{ControlKind, ControlPress, NodeCatalog, RefuseReason, ServerMessage};

use crate::support::{ControlsClient, Eventually, FakeNode, Harness};

struct Fixture;

impl Fixture {
    async fn client(harness: &Harness) -> ControlsClient {
        harness.set_controls(true, Harness::CONTROLS_SECRET);
        ControlsClient::connect(harness.port(), Harness::CONTROLS_SECRET).await.expect("the socket opens")
    }

    fn catalog() -> NodeCatalog {
        FakeNode::controls(&[
            ("record", ControlKind::Toggle),
            ("layer", ControlKind::Stepper),
            ("broken", ControlKind::Button),
        ])
    }

    fn slow(delay: Duration) -> FakeNode {
        let node = FakeNode::slow(delay);
        node.change_catalog(Self::catalog());
        node
    }

    fn refused(press: u64, reason: RefuseReason) -> ServerMessage {
        ServerMessage::Refused { press, reason }
    }

    fn press(control: &str, step: i8) -> ControlPress {
        ControlPress { mod_id: "fake".to_owned(), control: control.to_owned(), step }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_controls_press_reaches_the_member_as_call_body_control() {
    let harness = Harness::start(FakeNode::plain()).await;
    let member = Arc::new(FakeNode::with_catalog(Fixture::catalog()));
    let node = harness.join("beta", Arc::clone(&member)).await;
    let mut client = Fixture::client(&harness).await;

    client.press(7, Some("beta"), "layer", -1).await;
    assert_eq!(client.answer().await, ServerMessage::Accepted { press: 7 });
    client.press(8, None, "record", 0).await;
    assert_eq!(client.answer().await, ServerMessage::Accepted { press: 8 });

    let expected = [
        ("fake".to_owned(), "layer".to_owned(), Fixture::press("layer", -1)),
        ("fake".to_owned(), "record".to_owned(), Fixture::press("record", 0)),
    ];
    assert_eq!(member.presses(), expected);
    Harness::stop_node(node).await;
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_controls_press_reaches_a_mod_with_the_longest_id_a_descriptor_allows() {
    let mod_id = format!("@{}/{}", "s".repeat(64), "n".repeat(64));
    let mut catalog = Fixture::catalog();
    catalog.controls[0].mod_id = mod_id.clone();
    let harness = Harness::start(FakeNode::plain()).await;
    let member = Arc::new(FakeNode::with_catalog(catalog));
    let node = harness.join("beta", Arc::clone(&member)).await;
    let mut client = Fixture::client(&harness).await;

    client.press_mod(1, Some("beta"), &mod_id, "record", 0).await;
    assert_eq!(client.answer().await, ServerMessage::Accepted { press: 1 });

    let mut press = Fixture::press("record", 0);
    press.mod_id = mod_id.clone();
    assert_eq!(member.presses(), [(mod_id, "record".to_owned(), press)]);
    Harness::stop_node(node).await;
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_controls_press_is_refused_for_an_unknown_control_an_unavailable_control_and_two_instances() {
    let harness = Harness::start(FakeNode::with_catalog(Fixture::catalog())).await;
    let mut client = Fixture::client(&harness).await;

    client.press(1, None, "nothing", 0).await;
    assert_eq!(client.answer().await, Fixture::refused(1, RefuseReason::NotFound));
    client.press(2, Some("nobody"), "record", 0).await;
    assert_eq!(client.answer().await, Fixture::refused(2, RefuseReason::NotFound));

    let mut off = FakeNode::state("record", "");
    off.available = false;
    harness.fake.change_states(vec![off]);
    let registry = Arc::clone(harness.node.as_ref().unwrap().forwarder().unwrap().registry());
    let id = amml_hub::InstanceId::new("alpha");
    assert!(Eventually::wait(Harness::WAIT, || !registry.states(&id).is_empty()).await);
    client.press(3, None, "record", 0).await;
    assert_eq!(client.answer().await, Fixture::refused(3, RefuseReason::Unavailable));

    // the instance that cannot take it still counts
    let other = Arc::new(FakeNode::with_catalog(Fixture::catalog()));
    let node = harness.join("beta", Arc::clone(&other)).await;
    client.press(4, None, "record", 0).await;
    assert_eq!(client.answer().await, Fixture::refused(4, RefuseReason::Ambiguous));

    assert!(harness.fake.presses().is_empty());
    assert!(other.presses().is_empty());
    Harness::stop_node(node).await;
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_controls_press_with_a_wrong_step_or_no_done_answer_fails() {
    let harness = Harness::start(FakeNode::with_catalog(Fixture::catalog())).await;
    let mut client = Fixture::client(&harness).await;

    for (press, control, step) in [(1, "layer", 0), (2, "layer", 2), (3, "record", 1), (4, "broken", 0)] {
        client.press(press, None, control, step).await;
        assert_eq!(client.answer().await, Fixture::refused(press, RefuseReason::Failed), "press {press}");
    }

    assert_eq!(harness.fake.presses().len(), 1, "only the fitting step reaches the node");
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_controls_press_with_no_answer_in_time_fails_within_five_seconds() {
    let harness = Harness::start(Fixture::slow(Duration::from_secs(7))).await;
    let mut client = Fixture::client(&harness).await;
    let start = Instant::now();

    client.press(1, None, "record", 0).await;
    client.press(2, None, "record", 0).await;

    assert_eq!(client.answer().await, Fixture::refused(1, RefuseReason::Failed));
    assert_eq!(client.answer().await, Fixture::refused(2, RefuseReason::Failed));
    assert!(start.elapsed() < Duration::from_secs(5), "{:?}", start.elapsed());
    assert_eq!(harness.fake.presses().len(), 1, "a press past its time is not sent");
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn controls_presses_run_in_order_and_one_past_the_waiting_bound_fails() {
    let harness = Harness::start(Fixture::slow(Duration::from_millis(300))).await;
    let mut client = Fixture::client(&harness).await;

    client.press(1, None, "record", 0).await;
    assert!(Eventually::wait(Harness::WAIT, || harness.fake.presses().len() == 1).await);
    // eight wait behind the first; the next has no place
    for press in 2..=10 {
        client.press(press, None, "record", 0).await;
    }

    assert_eq!(client.answer().await, Fixture::refused(10, RefuseReason::Failed));
    for press in 1..=9 {
        assert_eq!(client.answer().await, ServerMessage::Accepted { press });
    }
    harness.stop().await;
}
