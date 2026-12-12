//! `HubNode`: real nodes in one process on a free port. Exactly one binds, the others register, one takes over
//! when the hub stops, a foreign program on the port turns the node off, a silent hub is marked stalled, a changed
//! catalog reaches the hub, and a call reaches its member.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use amml_hub::{CallPool, Forwarder, HubNode, HubRole, HubSupervisor, InstanceId};
use amml_hub_protocol::{CallFailure, CallReply, HubHello};
use axum::Json;
use axum::http::StatusCode;

use crate::support::{Eventually, FakeNode, FreePort, Harness, ResetServer, SideServer};

const SETTLE: Duration = Duration::from_secs(10);

// Nodes on one port.
struct Cluster {
    port: u16,
}

impl Cluster {
    fn new() -> Self {
        Self { port: FreePort::pick() }
    }

    fn node(&self, id: &str) -> HubNode {
        Harness::node(self.port, id, Arc::new(FakeNode::plain()))
    }

    fn roles(nodes: &[&HubNode]) -> (usize, usize) {
        let hubs = nodes.iter().filter(|node| node.role() == HubRole::Hub).count();
        let members = nodes.iter().filter(|node| node.role() == HubRole::Member).count();
        (hubs, members)
    }

    fn hub<'a>(nodes: &[&'a HubNode]) -> &'a HubNode {
        nodes.iter().find(|node| node.role() == HubRole::Hub).copied().expect("a hub")
    }

    // the tool names the hub lists for member `id`
    fn tools(hub: &HubNode, id: &str) -> Vec<String> {
        hub.forwarder()
            .and_then(|forwarder| forwarder.registry().get(&InstanceId::new(id)))
            .map(|info| {
                info.catalog.mods.iter().flat_map(|module| module.tools.iter().map(|tool| tool.name.clone())).collect()
            })
            .unwrap_or_default()
    }
}

#[test]
fn instance_id_from_folder_name() {
    assert_eq!(InstanceId::from_instance_dir(Some(Path::new("C:/x/inst-a")), 7).as_str(), "inst-a");
    assert_eq!(InstanceId::from_instance_dir(None, 7).as_str(), "instance-7");
    assert_eq!(InstanceId::from_instance_dir(Some(Path::new("")), 7).as_str(), "instance-7");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn exactly_one_of_three_nodes_becomes_hub() {
    let cluster = Arc::new(Cluster::new());
    let handle = tokio::runtime::Handle::current();
    let barrier = Arc::new(std::sync::Barrier::new(3));
    let starts: Vec<_> = ["a", "b", "c"]
        .into_iter()
        .map(|id| {
            let (cluster, barrier, handle) = (Arc::clone(&cluster), Arc::clone(&barrier), handle.clone());
            std::thread::spawn(move || {
                let _entered = handle.enter();
                barrier.wait();
                cluster.node(id)
            })
        })
        .collect();
    let nodes: Vec<HubNode> = starts.into_iter().map(|start| start.join().unwrap()).collect();
    let refs: Vec<&HubNode> = nodes.iter().collect();

    assert!(Eventually::wait(SETTLE, || Cluster::roles(&refs) == (1, 2)).await, "roles {:?}", Cluster::roles(&refs));
    assert_eq!(Cluster::hub(&refs).members(), ["a", "b", "c"]);
    for node in nodes {
        Harness::stop_node(node).await;
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn members_register_with_the_hub() {
    let cluster = Cluster::new();
    let hub = cluster.node("a");
    assert_eq!(hub.role(), HubRole::Hub);
    let b = cluster.node("b");
    let c = cluster.node("c");
    assert!(Eventually::wait(SETTLE, || hub.members() == ["a", "b", "c"]).await, "members {:?}", hub.members());
    assert_eq!((b.role(), c.role()), (HubRole::Member, HubRole::Member));
    assert!(b.members().is_empty(), "a member serves no one");

    Harness::stop_node(c).await;
    assert!(Eventually::wait(Duration::from_secs(2), || hub.members() == ["a", "b"]).await, "{:?}", hub.members());
    Harness::stop_node(b).await;
    Harness::stop_node(hub).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn same_instance_id_gets_pid_suffix() {
    let cluster = Cluster::new();
    let hub = cluster.node("a");
    assert_eq!(hub.role(), HubRole::Hub);
    let twin = cluster.node("a");
    let renamed = format!("a-{}", std::process::id());

    let joined = Eventually::wait(SETTLE, || hub.members() == ["a".to_string(), renamed.clone()]).await;

    assert!(joined, "members {:?}", hub.members());
    assert_eq!(twin.role(), HubRole::Member);
    Harness::stop_node(twin).await;
    Harness::stop_node(hub).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn when_the_hub_stops_one_member_takes_over_and_the_rest_reregister() {
    let cluster = Cluster::new();
    let hub = cluster.node("a");
    let b = cluster.node("b");
    let c = cluster.node("c");
    assert!(Eventually::wait(SETTLE, || hub.members() == ["a", "b", "c"]).await, "members {:?}", hub.members());

    Harness::stop_node(hub).await;
    let rest = [&b, &c];
    assert!(Eventually::wait(SETTLE, || Cluster::roles(&rest) == (1, 1)).await, "roles {:?}", Cluster::roles(&rest));
    let new_hub = Cluster::hub(&rest);
    assert!(Eventually::wait(SETTLE, || new_hub.members() == ["b", "c"]).await, "members {:?}", new_hub.members());
    Harness::stop_node(b).await;
    Harness::stop_node(c).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn foreign_server_turns_node_off() {
    let cluster = Cluster::new();
    let hits = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&hits);
    let foreign = axum::Router::new().fallback(move || {
        let counted = Arc::clone(&counted);
        async move {
            counted.fetch_add(1, Ordering::SeqCst);
            (StatusCode::OK, r#"{"server":"another-program","protocol":1}"#)
        }
    });
    let server = SideServer::start(cluster.port, foreign);

    let node = cluster.node("a");
    assert!(Eventually::wait(SETTLE, || hits.load(Ordering::SeqCst) >= 1).await, "the node never asked");
    tokio::time::sleep(Duration::from_millis(1500)).await;
    let asked = hits.load(Ordering::SeqCst);
    assert_eq!(asked, 1, "the node asks once and stays off");
    assert_eq!(node.role(), HubRole::Off);
    assert!(node.members().is_empty());

    Harness::stop_node(node).await;
    server.stop();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_silent_hub_is_marked_stalled_after_five_seconds() {
    let cluster = Cluster::new();
    let silent = axum::Router::new()
        .route("/member/hello", axum::routing::get(|| async { Json(HubHello::new()) }))
        .route("/member/register", axum::routing::post(|| async { Json(HubHello::new()) }))
        .fallback(std::future::pending::<StatusCode>);
    let server = SideServer::start(cluster.port, silent);

    let node = cluster.node("a");
    assert!(Eventually::wait(SETTLE, || node.role() == HubRole::Member).await, "role {:?}", node.role());
    let registered = Instant::now();
    assert!(Eventually::wait(SETTLE, || node.role() == HubRole::Stalled).await, "role {:?}", node.role());
    let after = registered.elapsed();
    assert!(after >= Duration::from_millis(4500), "stalled after {after:?}");
    assert!(after <= Duration::from_secs(8), "stalled after {after:?}");

    server.stop();
    assert!(
        Eventually::wait(SETTLE, || node.role() == HubRole::Hub).await,
        "the stalled hub let the port go, but the node is {:?}",
        node.role()
    );
    Harness::stop_node(node).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_hub_that_resets_the_connection_does_not_turn_the_node_off() {
    let cluster = Cluster::new();
    let server = ResetServer::start(cluster.port, 3);
    let node = cluster.node("a");
    assert!(Eventually::wait(SETTLE, || server.accepted() == 3).await, "accepted {}", server.accepted());
    server.stop();
    assert!(
        Eventually::wait(SETTLE, || node.role() == HubRole::Hub).await,
        "the port came free, but the node is {:?}",
        node.role()
    );
    Harness::stop_node(node).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_program_that_always_breaks_the_connection_turns_the_node_off_after_the_limit() {
    let cluster = Cluster::new();
    let limit = HubSupervisor::<FakeNode>::GARBLED_LIMIT as usize;
    let server = ResetServer::start(cluster.port, usize::MAX);
    let node = cluster.node("a");
    assert!(Eventually::wait(SETTLE, || server.accepted() >= limit).await, "accepted {}", server.accepted());
    tokio::time::sleep(Duration::from_millis(1000)).await;
    assert_eq!(server.accepted(), limit, "the node stops asking at the limit");
    assert_eq!(node.role(), HubRole::Off);
    Harness::stop_node(node).await;
    server.stop();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn member_catalog_change_reaches_hub() {
    let harness = Harness::start(FakeNode::plain()).await;
    let member = Arc::new(FakeNode::with_tools(&["fake_one"]));
    let node = harness.join("beta", Arc::clone(&member)).await;
    let hub = harness.node.as_ref().unwrap();
    assert_eq!(Cluster::tools(hub, "beta"), ["fake_one"]);

    member.change_catalog(FakeNode::catalog(&["fake_one", "fake_two"]));

    let seen = Eventually::wait(SETTLE, || Cluster::tools(hub, "beta") == ["fake_one", "fake_two"]).await;
    assert!(seen, "the hub lists {:?}", Cluster::tools(hub, "beta"));
    assert_eq!(Cluster::tools(hub, "alpha"), ["fake_ping"], "the other instances keep theirs");
    Harness::stop_node(node).await;
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_catalog_of_the_hub_itself_follows_its_node() {
    let harness = Harness::start(FakeNode::plain()).await;
    let hub = harness.node.as_ref().unwrap();

    harness.fake.change_catalog(FakeNode::catalog(&["fake_ping", "fake_new"]));

    let seen = Eventually::wait(SETTLE, || Cluster::tools(hub, "alpha") == ["fake_ping", "fake_new"]).await;
    assert!(seen, "the hub lists {:?}", Cluster::tools(hub, "alpha"));
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_call_reaches_a_member_and_the_hub_itself() {
    let harness = Harness::start(FakeNode::plain()).await;
    let member = Arc::new(FakeNode::plain());
    let node = harness.join("beta", Arc::clone(&member)).await;
    let forwarder = harness.node.as_ref().unwrap().forwarder().expect("the hub serves");

    let remote = forwarder.send(&InstanceId::new("beta"), FakeNode::request("fake_remote", 5_000)).await;
    let own = forwarder.send(&InstanceId::new("alpha"), FakeNode::request("fake_own", 5_000)).await;

    assert_eq!(FakeNode::text(&remote), "fake_remote");
    assert_eq!(FakeNode::text(&own), "fake_own");
    assert_eq!(member.calls(), ["fake_remote"]);
    assert_eq!(harness.fake.calls(), ["fake_own"]);
    Harness::stop_node(node).await;
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_slow_member_call_times_out_at_its_deadline() {
    let harness = Harness::start(FakeNode::plain()).await;
    let node = harness.join("beta", Arc::new(FakeNode::slow(Duration::from_secs(3)))).await;
    let forwarder = harness.node.as_ref().unwrap().forwarder().expect("the hub serves");
    let started = Instant::now();

    let reply = forwarder.send(&InstanceId::new("beta"), FakeNode::request("fake_slow", 400)).await;

    assert_eq!(reply, CallReply::Failed(CallFailure::Timeout));
    assert!(started.elapsed() < Duration::from_secs(2), "waited {:?}", started.elapsed());
    Harness::stop_node(node).await;
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_call_that_panics_in_a_member_is_reported_as_panicked() {
    let harness = Harness::start(FakeNode::plain()).await;
    let node = harness.join("beta", Arc::new(FakeNode::panicking())).await;
    let forwarder = harness.node.as_ref().unwrap().forwarder().expect("the hub serves");

    let reply = forwarder.send(&InstanceId::new("beta"), FakeNode::request("fake_boom", 5_000)).await;

    assert_eq!(reply, CallReply::Failed(CallFailure::Panicked));
    Harness::stop_node(node).await;
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn slow_calls_of_a_member_run_at_the_same_time() {
    let harness = Harness::start(FakeNode::plain()).await;
    let node = harness.join("beta", Arc::new(FakeNode::slow(Duration::from_millis(800)))).await;
    let forwarder = harness.node.as_ref().unwrap().forwarder().expect("the hub serves");
    let started = Instant::now();

    let target = InstanceId::new("beta");
    let (first, second) = tokio::join!(
        forwarder.send(&target, FakeNode::request("fake_a", 10_000)),
        forwarder.send(&target, FakeNode::request("fake_b", 10_000)),
    );

    assert_eq!((FakeNode::text(&first), FakeNode::text(&second)), ("fake_a".to_owned(), "fake_b".to_owned()));
    assert!(
        started.elapsed() < Duration::from_millis(1500),
        "the calls ran one after the other: {:?}",
        started.elapsed()
    );
    Harness::stop_node(node).await;
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn slow_calls_of_the_hub_itself_run_at_the_same_time() {
    let harness = Harness::start(FakeNode::slow(Duration::from_millis(800))).await;
    let forwarder = harness.node.as_ref().unwrap().forwarder().expect("the hub serves");
    let started = Instant::now();

    let target = InstanceId::new("alpha");
    let (first, second) = tokio::join!(
        forwarder.send(&target, FakeNode::request("fake_a", 10_000)),
        forwarder.send(&target, FakeNode::request("fake_b", 10_000)),
    );

    assert_eq!((FakeNode::text(&first), FakeNode::text(&second)), ("fake_a".to_owned(), "fake_b".to_owned()));
    assert!(
        started.elapsed() < Duration::from_millis(1500),
        "the calls ran one after the other: {:?}",
        started.elapsed()
    );
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_call_past_the_concurrency_limit_is_busy() {
    let harness = Harness::start(FakeNode::plain()).await;
    let member = Arc::new(FakeNode::slow(Duration::from_secs(2)));
    let node = harness.join("beta", Arc::clone(&member)).await;
    let forwarder = harness.node.as_ref().unwrap().forwarder().expect("the hub serves");
    let running: Vec<_> = (0..CallPool::MAX_CONCURRENT)
        .map(|index| {
            let forwarder = Arc::clone(&forwarder);
            tokio::spawn(async move {
                forwarder.send(&InstanceId::new("beta"), FakeNode::request(&format!("fake_{index}"), 10_000)).await
            })
        })
        .collect();
    assert!(
        Eventually::wait(SETTLE, || member.calls().len() == CallPool::MAX_CONCURRENT).await,
        "{:?}",
        member.calls()
    );

    let extra = forwarder.send(&InstanceId::new("beta"), FakeNode::request("fake_extra", 10_000)).await;

    assert_eq!(extra, CallReply::Failed(CallFailure::Busy));
    assert!(!member.calls().contains(&"fake_extra".to_owned()), "the refused call never ran");
    for call in running {
        assert!(matches!(call.await.unwrap(), CallReply::Tool(_)));
    }
    Harness::stop_node(node).await;
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_expired_call_is_never_run_by_the_member() {
    let harness = Harness::start(FakeNode::plain()).await;
    let member = Arc::new(FakeNode::plain());
    let node = harness.join("beta", Arc::clone(&member)).await;
    let forwarder = harness.node.as_ref().unwrap().forwarder().expect("the hub serves");
    let mut expired = FakeNode::request("fake_expired", 0);
    expired.deadline_ms = Forwarder::now_ms().saturating_sub(1);

    let reply = forwarder.send(&InstanceId::new("beta"), expired).await;
    let live = forwarder.send(&InstanceId::new("beta"), FakeNode::request("fake_live", 5_000)).await;

    assert_eq!(reply, CallReply::Failed(CallFailure::Timeout));
    assert_eq!(FakeNode::text(&live), "fake_live");
    assert_eq!(member.calls(), ["fake_live"], "the expired call never reached the node");
    Harness::stop_node(node).await;
    harness.stop().await;
}

// No crypto provider is installed here: a workspace build that turns on a reqwest feature that needs one cannot build
// the client of the link. The node must then stay off instead of panicking.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_node_that_cannot_build_its_client_stays_off_without_a_panic() {
    let cluster = Cluster::new();
    let held = axum::Router::new().fallback(|| async { (StatusCode::OK, "not a hub") });
    let server = SideServer::start(cluster.port, held);

    let node = amml_hub::HubNode::start(
        &tokio::runtime::Handle::current(),
        amml_hub::HubConfig::new(cluster.port),
        Arc::new(FakeNode::plain()),
        InstanceId::new("a"),
    );

    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert_eq!(node.role(), HubRole::Off);
    Harness::stop_node(node).await;
    server.stop();
}
