//! Control states: a change on a node reaches the registry of the hub, within the bounds of the registry.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use amml_hub::{
    HubConfig, HubNode, HubRole, HubServer, InstanceId, MemberInfo, MemberRegistry, MemberRoute, ServeFn, ServeHandle,
};
use amml_hub_protocol::{ControlState, StatePost};
use axum::extract::Request;
use axum::http::{StatusCode, Uri};
use axum::middleware::Next;
use axum::response::IntoResponse;
use tokio_util::sync::CancellationToken;

use crate::support::{CryptoProvider, Eventually, FakeNode, FreePort, Harness};

const SOON: Duration = Duration::from_secs(1);

// The states the hub of `node` holds for member `id`.
struct Held;

impl Held {
    fn by(node: &HubNode, id: &str) -> Vec<ControlState> {
        node.forwarder().map(|forwarder| forwarder.registry().states(&InstanceId::new(id))).unwrap_or_default()
    }

    fn member(id: &str) -> MemberInfo {
        MemberInfo::new(InstanceId::new(id), 1, false, FakeNode::catalog(&["ping"]))
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_changed_state_reaches_the_registry() {
    let harness = Harness::start(FakeNode::plain()).await;
    let member = Arc::new(FakeNode::plain());
    let node = harness.join("beta", Arc::clone(&member)).await;
    let hub = harness.node.as_ref().unwrap();

    member.change_states(vec![FakeNode::state("record", "12:41")]);

    let seen = Eventually::wait(SOON, || Held::by(hub, "beta") == [FakeNode::state("record", "12:41")]).await;
    assert!(seen, "the hub holds {:?}", Held::by(hub, "beta"));
    member.change_states(Vec::new());
    assert!(Eventually::wait(SOON, || Held::by(hub, "beta").is_empty()).await, "{:?}", Held::by(hub, "beta"));
    Harness::stop_node(node).await;
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_changed_state_of_the_hub_itself_reaches_the_registry() {
    let harness = Harness::start(FakeNode::plain()).await;
    let hub = harness.node.as_ref().unwrap();

    harness.fake.change_states(vec![FakeNode::state("record", "0:01")]);

    let seen = Eventually::wait(SOON, || Held::by(hub, "alpha") == [FakeNode::state("record", "0:01")]).await;
    assert!(seen, "the hub holds {:?}", Held::by(hub, "alpha"));
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_state_change_arrives_well_under_a_second() {
    let harness = Harness::start(FakeNode::plain()).await;
    let member = Arc::new(FakeNode::plain());
    let node = harness.join("beta", Arc::clone(&member)).await;
    let registry = Arc::clone(harness.node.as_ref().unwrap().forwarder().expect("the hub serves").registry());
    let limit = Duration::from_millis(500);

    for (id, fake) in [("beta", &member), ("alpha", &harness.fake)] {
        let id = InstanceId::new(id);
        for round in 0..5 {
            let state = FakeNode::state("record", &round.to_string());
            let mut changes = registry.changes();
            fake.change_states(vec![state.clone()]);
            let arrived = tokio::time::timeout(limit, async {
                while registry.states(&id) != [state.clone()] {
                    changes.changed().await.unwrap();
                }
            })
            .await;
            assert!(arrived.is_ok(), "{id}: round {round} took over {limit:?}");
        }
    }
    Harness::stop_node(node).await;
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn states_survive_a_new_registration_of_the_same_process() {
    let harness = Harness::start(FakeNode::plain()).await;
    let member = Arc::new(FakeNode::plain());
    member.change_states(vec![FakeNode::state("record", "12:41")]);
    let node = harness.join("beta", Arc::clone(&member)).await;
    let hub = harness.node.as_ref().unwrap();
    assert!(Eventually::wait(SOON, || !Held::by(hub, "beta").is_empty()).await, "the first states never came");

    member.change_catalog(FakeNode::catalog(&["fake_new"]));

    let registry = Arc::clone(hub.forwarder().expect("the hub serves").registry());
    let again = Eventually::wait(Harness::WAIT, || {
        registry.get(&InstanceId::new("beta")).is_some_and(|info| info.catalog == FakeNode::catalog(&["fake_new"]))
    })
    .await;
    assert!(again, "the member did not register again");
    assert_eq!(Held::by(hub, "beta"), [FakeNode::state("record", "12:41")]);
    Harness::stop_node(node).await;
    harness.stop().await;
}

#[test]
fn a_new_registration_keeps_the_states_of_the_same_process_only() {
    let registry = MemberRegistry::new();
    let id = InstanceId::new("beta");
    registry.register(Held::member("beta")).unwrap();
    assert!(registry.set_states(&id, vec![FakeNode::state("record", "12:41")]));

    registry.register(Held::member("beta")).unwrap();
    assert_eq!(registry.states(&id), [FakeNode::state("record", "12:41")]);

    registry.unregister(&id);
    registry.register(Held::member("beta")).unwrap();
    assert!(registry.states(&id).is_empty(), "a member that left starts with no states");
}

#[test]
fn the_registry_cuts_the_states_of_a_member_to_its_bounds() {
    let registry = MemberRegistry::new();
    let id = InstanceId::new("beta");
    registry.register(Held::member("beta")).unwrap();
    let long = "\u{e9}".repeat(MemberRegistry::MAX_TEXT_CHARS + 1);
    let states = (0..=MemberRegistry::MAX_STATES).map(|index| FakeNode::state(&index.to_string(), &long)).collect();

    assert!(registry.set_states(&id, states));

    let held = registry.states(&id);
    assert_eq!(held.len(), MemberRegistry::MAX_STATES);
    assert_eq!(held.last().map(|state| state.control.clone()), Some((MemberRegistry::MAX_STATES - 1).to_string()));
    assert_eq!(held[0].text, Some("\u{e9}".repeat(MemberRegistry::MAX_TEXT_CHARS)));
}

#[test]
fn a_member_change_raises_the_changes_and_the_same_states_do_not() {
    let registry = MemberRegistry::new();
    let id = InstanceId::new("beta");
    let mut changes = registry.changes();
    let mut raised = move || {
        let changed = changes.has_changed().unwrap();
        changes.mark_unchanged();
        changed
    };
    assert!(!registry.set_states(&id, vec![FakeNode::state("record", "1")]), "not a member");
    assert!(!raised());

    registry.register(Held::member("beta")).unwrap();
    assert!(raised(), "register");
    registry.set_states(&id, vec![FakeNode::state("record", "1")]);
    assert!(raised(), "new states");
    registry.set_states(&id, vec![FakeNode::state("record", "1")]);
    assert!(!raised(), "the same states");
    registry.set_catalog(&id, FakeNode::catalog(&["pong"]));
    assert!(raised(), "new catalog");
    registry.unregister(&id);
    assert!(raised(), "unregister");
    registry.register(Held::member("beta")).unwrap();
    raised();
    registry.prune(Duration::ZERO);
    assert!(raised(), "prune");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_refused_state_post_is_not_tried_again_at_once() {
    CryptoProvider::install();
    let port = FreePort::pick();
    let posts = Arc::new(AtomicUsize::new(0));
    let hub = HubNode::start_with(
        &tokio::runtime::Handle::current(),
        HubConfig::new(port),
        Arc::new(FakeNode::plain()),
        InstanceId::new("alpha"),
        OldHub::serve_fn(Arc::clone(&posts), Some(StatusCode::PAYLOAD_TOO_LARGE)),
    );
    assert!(Eventually::wait(Harness::WAIT, || hub.role() == HubRole::Hub && hub.forwarder().is_some()).await);
    let node = Harness::node(port, "beta", Arc::new(FakeNode::plain()));
    assert!(Eventually::wait(Harness::WAIT, || posts.load(Ordering::SeqCst) == 1).await, "no state post");

    tokio::time::sleep(Duration::from_secs(2)).await;
    assert_eq!(posts.load(Ordering::SeqCst), 1, "the post was tried again at once");

    let again = Eventually::wait(Harness::WAIT, || posts.load(Ordering::SeqCst) == 2).await;
    assert!(again, "the post is not tried again after the wait");
    Harness::stop_node(node).await;
    Harness::stop_node(hub).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_state_post_of_an_unknown_member_is_refused() {
    let harness = Harness::start(FakeNode::plain()).await;
    let post = StatePost { id: "nobody".to_owned(), states: vec![FakeNode::state("record", "1")] };

    let response = CryptoProvider::client()
        .post(format!("http://127.0.0.1:{}{}", harness.port(), MemberRoute::STATE))
        .header("content-type", "application/json")
        .body(serde_json::to_string(&post).unwrap())
        .send()
        .await
        .unwrap();

    assert_eq!(response.status().as_u16(), 404);
    assert!(Held::by(harness.node.as_ref().unwrap(), "nobody").is_empty());
    harness.stop().await;
}

// A hub from before the state route, or one that refuses state posts.
struct OldHub;

impl OldHub {
    // the path such a hub gets in place of the state path: it has no route for it
    const UNKNOWN: &'static str = "/member/unknown";

    // the router of the real hub server, which never sees the state path: `status` of None sends the post on under a
    // path the router does not know, else the post is answered with `status`. Counts the posts it got
    fn serve_fn(posts: Arc<AtomicUsize>, status: Option<StatusCode>) -> ServeFn {
        ServeFn::new(move |listener, forwarder, cancel| {
            let posts = Arc::clone(&posts);
            let gate = Harness::gate(&Harness::enabled_store());
            let port = listener.local_addr()?.port();
            let real = HubServer::router(port, forwarder, gate, cancel.child_token());
            let router = axum::Router::new().fallback_service(real).layer(axum::middleware::from_fn(
                move |mut request: Request, next: Next| {
                    let posts = Arc::clone(&posts);
                    async move {
                        if request.uri().path() == MemberRoute::STATE {
                            posts.fetch_add(1, Ordering::SeqCst);
                            match status {
                                Some(status) => return status.into_response(),
                                None => *request.uri_mut() = Uri::from_static(Self::UNKNOWN),
                            }
                        }
                        next.run(request).await
                    }
                },
            ));
            let listener = tokio::net::TcpListener::from_std(listener)?;
            let stop = CancellationToken::new();
            let stopped = stop.clone();
            let task = tokio::spawn(async move {
                let _ = axum::serve(listener, router).with_graceful_shutdown(stopped.cancelled_owned()).await;
            });
            Ok(ServeHandle::new(stop, task))
        })
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_hub_without_the_state_route_keeps_the_member() {
    CryptoProvider::install();
    let port = FreePort::pick();
    let posts = Arc::new(AtomicUsize::new(0));
    let hub = HubNode::start_with(
        &tokio::runtime::Handle::current(),
        HubConfig::new(port),
        Arc::new(FakeNode::plain()),
        InstanceId::new("alpha"),
        OldHub::serve_fn(Arc::clone(&posts), None),
    );
    assert!(Eventually::wait(Harness::WAIT, || hub.role() == HubRole::Hub && hub.forwarder().is_some()).await);
    let member = Arc::new(FakeNode::plain());
    let node = Harness::node(port, "beta", Arc::clone(&member));
    assert!(Eventually::wait(Harness::WAIT, || posts.load(Ordering::SeqCst) == 1).await, "no state post");

    member.change_states(vec![FakeNode::state("record", "1")]);
    tokio::time::sleep(Duration::from_secs(3)).await;

    let forwarder = hub.forwarder().expect("the hub serves");
    let reply = forwarder.send(&InstanceId::new("beta"), FakeNode::request("fake_after", 5_000)).await;
    assert_eq!(FakeNode::text(&reply), "fake_after");
    assert_eq!(node.role(), HubRole::Member);
    assert_eq!(posts.load(Ordering::SeqCst), 1, "no more posts until the next registration");

    member.change_catalog(FakeNode::catalog(&["fake_new"]));
    let again = Eventually::wait(Harness::WAIT, || posts.load(Ordering::SeqCst) == 2).await;
    assert!(again, "a new registration tries the state route again");
    Harness::stop_node(node).await;
    Harness::stop_node(hub).await;
}
