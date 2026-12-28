//! What an open `/controls` socket is told.

use std::sync::Arc;
use std::time::Duration;

use amml_hub::{ControlBounds, ControlsTiming};
use amml_hub_protocol::{ControlKind, ControlState, InstanceControls, NodeCatalog, ServerMessage};

use crate::support::{ControlsClient, ControlsServer, FakeNode, Harness};

struct Fixture;

impl Fixture {
    async fn client(harness: &Harness) -> ControlsClient {
        harness.set_controls(true, Harness::CONTROLS_SECRET);
        ControlsClient::connect(harness.port(), Harness::CONTROLS_SECRET).await.expect("the socket opens")
    }

    fn hub() -> FakeNode {
        FakeNode::with_catalog(FakeNode::controls(&[("record", ControlKind::Toggle)]))
    }

    fn instance(id: &str, control: &str) -> InstanceControls {
        let groups = FakeNode::controls(&[(control, ControlKind::Toggle)]).controls;
        InstanceControls { id: id.to_owned(), groups: Arc::new(groups) }
    }

    // a catalog with 1 MiB of icons
    fn full_of_icons() -> NodeCatalog {
        let ids: Vec<String> = (0..128).map(|index| index.to_string()).collect();
        let controls: Vec<(&str, ControlKind)> = ids.iter().map(|id| (id.as_str(), ControlKind::Button)).collect();
        let mut catalog = FakeNode::controls(&controls[..64]);
        catalog.controls.extend(FakeNode::controls(&controls[64..]).controls);
        for control in catalog.controls.iter_mut().flat_map(|group| &mut group.controls) {
            control.icon = Some("x".repeat(8 * 1024));
        }
        catalog
    }

    fn state(instance: &str, states: Vec<ControlState>) -> ServerMessage {
        ServerMessage::State { instance: instance.to_owned(), states }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_client_gets_the_catalog_then_each_state_change_of_the_controls() {
    let harness = Harness::start(Fixture::hub()).await;
    let mut client = Fixture::client(&harness).await;

    let catalog = ServerMessage::Catalog { instances: vec![Fixture::instance("alpha", "record")] };
    assert_eq!(client.next().await, Some(catalog));
    assert_eq!(client.next().await, Some(Fixture::state("alpha", Vec::new())));

    harness.fake.change_states(vec![FakeNode::state("record", "0:01")]);
    assert_eq!(client.next().await, Some(Fixture::state("alpha", vec![FakeNode::state("record", "0:01")])));
    harness.fake.change_states(vec![FakeNode::state("record", "0:02")]);
    assert_eq!(client.next().await, Some(Fixture::state("alpha", vec![FakeNode::state("record", "0:02")])));
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_controls_catalog_comes_again_only_when_it_changed() {
    let harness = Harness::start(Fixture::hub()).await;
    let mut client = Fixture::client(&harness).await;
    client.next().await;
    client.next().await;

    // an instance with no control group changes nothing for the client
    let plain = harness.join("beta", Arc::new(FakeNode::plain())).await;
    let shot = FakeNode::controls(&[("shot", ControlKind::Toggle)]);
    let member = harness.join("gamma", Arc::new(FakeNode::with_catalog(shot))).await;

    let instances = vec![Fixture::instance("alpha", "record"), Fixture::instance("gamma", "shot")];
    assert_eq!(client.next().await, Some(ServerMessage::Catalog { instances }));
    assert_eq!(client.next().await, Some(Fixture::state("alpha", Vec::new())));
    assert_eq!(client.next().await, Some(Fixture::state("gamma", Vec::new())));

    Harness::stop_node(member).await;
    let catalog = ServerMessage::Catalog { instances: vec![Fixture::instance("alpha", "record")] };
    assert_eq!(client.next().await, Some(catalog));
    Harness::stop_node(plain).await;
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_slow_controls_press_does_not_stop_the_state_messages() {
    let slow = FakeNode::slow(Duration::from_secs(2));
    slow.change_catalog(FakeNode::controls(&[("record", ControlKind::Toggle)]));
    let harness = Harness::start(slow).await;
    let mut client = Fixture::client(&harness).await;
    client.next().await;
    client.next().await;

    client.press(1, None, "record", 0).await;
    harness.fake.change_states(vec![FakeNode::state("record", "0:01")]);

    assert_eq!(client.next().await, Some(Fixture::state("alpha", vec![FakeNode::state("record", "0:01")])));
    assert_eq!(client.next().await, Some(ServerMessage::Accepted { press: 1 }));
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_frame_that_is_no_message_leaves_the_controls_socket_open() {
    let harness = Harness::start(Fixture::hub()).await;
    let mut client = Fixture::client(&harness).await;

    client.send_text("not json").await;
    client.send_text(r#"{"type":"nothing"}"#).await;
    client.press(3, None, "record", 0).await;

    assert_eq!(client.answer().await, ServerMessage::Accepted { press: 3 });
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_controls_catalog_is_cut_to_its_total_bound_and_still_reaches_the_client() {
    let server = ControlsServer::start(ControlsTiming::default()).await;
    let ids: Vec<String> = (0..10).map(|index| format!("{index:02}")).collect();
    for id in &ids {
        server.register(id, Fixture::full_of_icons());
    }
    let mut client = server.connect().await.unwrap();

    let message = client.next().await.expect("the catalog");

    let length = serde_json::to_string(&message).unwrap().len();
    assert!(length <= ControlBounds::MAX_CATALOG_BYTES + 1024, "{length}");
    let ServerMessage::Catalog { instances } = message else { panic!("not a catalog") };
    let icons = |instance: &InstanceControls| {
        instance.groups.iter().flat_map(|group| &group.controls).filter(|control| control.icon.is_some()).count()
    };
    assert_eq!(instances.len(), ids.len(), "icons go before instances");
    assert_eq!(icons(&instances[0]), 128);
    assert_eq!(icons(&instances[9]), 0);
    for id in &ids {
        assert_eq!(client.next().await, Some(Fixture::state(id, Vec::new())));
    }
}
