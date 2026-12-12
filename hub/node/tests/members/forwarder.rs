//! `Forwarder`: a call reaches the member it names, the reply comes back, the call waits until its deadline, and the
//! queues and the pending map are bounded.

use std::sync::Arc;
use std::time::{Duration, Instant};

use amml_hub::{Forwarder, InstanceId, MemberInfo, MemberRegistry};
use amml_hub_protocol::{CallFailure, CallReply};

use crate::support::{Eventually, FakeNode};

struct Members;

impl Members {
    fn registry(ids: &[&str]) -> Arc<MemberRegistry> {
        let registry = MemberRegistry::new_shared();
        for id in ids {
            registry.register(MemberInfo::new(InstanceId::new(*id), 1, false, FakeNode::catalog(&["ping"]))).unwrap();
        }
        registry
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_call_reaches_the_named_member_and_returns_its_reply() {
    let registry = Members::registry(&["a", "b"]);
    let forwarder = Forwarder::new_shared(Arc::clone(&registry));
    let answering = Arc::clone(&forwarder);
    let queue = Arc::clone(&registry);
    let member = tokio::spawn(async move {
        let forwarded = queue.next(&InstanceId::new("b"), Duration::from_secs(5)).await.unwrap().unwrap();
        assert_eq!(forwarded.request.name, "fake_stop");
        answering.complete(forwarded.call, &InstanceId::new("b"), CallReply::Failed(CallFailure::Closed))
    });

    let reply = forwarder.send(&InstanceId::new("b"), FakeNode::request("fake_stop", 5_000)).await;
    assert_eq!(reply, CallReply::Failed(CallFailure::Closed));
    assert!(member.await.unwrap());
    assert_eq!(registry.next(&InstanceId::new("a"), Duration::from_millis(20)).await, Ok(None));
    assert_eq!(forwarder.pending(), 0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_unanswered_call_times_out_and_a_late_reply_is_dropped() {
    let registry = Members::registry(&["a"]);
    let forwarder = Forwarder::new_shared(Arc::clone(&registry));
    let queue = Arc::clone(&registry);
    let member =
        tokio::spawn(async move { queue.next(&InstanceId::new("a"), Duration::from_secs(5)).await.unwrap().unwrap() });
    let reply = forwarder.send(&InstanceId::new("a"), FakeNode::request("fake_status", 200)).await;
    assert_eq!(reply, CallReply::Failed(CallFailure::Timeout));
    assert_eq!(forwarder.pending(), 0);
    let late = member.await.unwrap();
    assert!(
        !forwarder.complete(late.call, &InstanceId::new("a"), CallReply::Failed(CallFailure::Closed)),
        "a late reply finds no call"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn expired_calls_in_the_queue_are_dropped_and_free_their_space() {
    let registry = Members::registry(&["a"]);
    let forwarder = Forwarder::new(Arc::clone(&registry));
    for _ in 0..MemberRegistry::QUEUE {
        let mut request = FakeNode::request("fake_old", 0);
        request.deadline_ms = 1;
        assert_eq!(forwarder.send(&InstanceId::new("a"), request).await, CallReply::Failed(CallFailure::Timeout));
    }
    let full = registry.submit(
        &InstanceId::new("a"),
        amml_hub_protocol::Forwarded { call: 1, request: FakeNode::request("fake_new", 5_000) },
    );
    assert_eq!(full, Err(CallFailure::Busy), "the expired calls hold the queue until it is read");

    let given = registry.next(&InstanceId::new("a"), Duration::from_millis(50)).await;
    assert_eq!(given, Ok(None), "no expired call is given out");

    let space = registry.submit(
        &InstanceId::new("a"),
        amml_hub_protocol::Forwarded { call: 2, request: FakeNode::request("fake_new", 5_000) },
    );
    assert_eq!(space, Ok(()));
    let next = registry.next(&InstanceId::new("a"), Duration::from_millis(50)).await.unwrap().unwrap();
    assert_eq!(next.request.name, "fake_new");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn call_waits_until_its_deadline() {
    let forwarder = Forwarder::new(Members::registry(&["a"]));
    let started = Instant::now();

    let reply = forwarder.send(&InstanceId::new("a"), FakeNode::request("fake_status", 300)).await;

    let waited = started.elapsed();
    assert_eq!(reply, CallReply::Failed(CallFailure::Timeout));
    assert!(waited >= Duration::from_millis(250), "gave up after {waited:?}");
    assert!(waited < Duration::from_secs(2), "waited {waited:?}, not the deadline");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_deadline_in_the_past_times_out_at_once() {
    let forwarder = Forwarder::new(Members::registry(&["a"]));
    let started = Instant::now();
    let mut request = FakeNode::request("fake_status", 0);
    request.deadline_ms = 1;

    let reply = forwarder.send(&InstanceId::new("a"), request).await;

    assert_eq!(reply, CallReply::Failed(CallFailure::Timeout));
    assert!(started.elapsed() < Duration::from_millis(500));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_unknown_member_is_not_found() {
    let forwarder = Forwarder::new(Members::registry(&["a"]));
    let reply = forwarder.send(&InstanceId::new("zed"), FakeNode::request("fake_status", 5_000)).await;
    assert_eq!(reply, CallReply::Failed(CallFailure::NotFound));
    assert_eq!(forwarder.pending(), 0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_full_member_queue_is_busy() {
    let registry = Members::registry(&["a"]);
    let forwarder = Forwarder::new_shared(registry);
    for _ in 0..MemberRegistry::QUEUE {
        let waiting = Arc::clone(&forwarder);
        tokio::spawn(async move { waiting.send(&InstanceId::new("a"), FakeNode::request("fake_status", 5_000)).await });
    }
    assert!(Eventually::wait(Duration::from_secs(3), || forwarder.pending() == MemberRegistry::QUEUE).await);
    let reply = forwarder.send(&InstanceId::new("a"), FakeNode::request("fake_status", 5_000)).await;
    assert_eq!(reply, CallReply::Failed(CallFailure::Busy));
    assert_eq!(forwarder.pending(), MemberRegistry::QUEUE);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_pending_map_refuses_past_capacity() {
    let full: Vec<String> =
        (0..Forwarder::PENDING_CAPACITY / MemberRegistry::QUEUE).map(|index| format!("m{index:02}")).collect();
    let mut ids: Vec<&str> = full.iter().map(String::as_str).collect();
    ids.push("spare");
    let registry = Members::registry(&ids);
    let forwarder = Forwarder::new_shared(Arc::clone(&registry));
    for id in &full {
        for _ in 0..MemberRegistry::QUEUE {
            let (waiting, id) = (Arc::clone(&forwarder), InstanceId::new(id.as_str()));
            tokio::spawn(async move { waiting.send(&id, FakeNode::request("fake_status", 5_000)).await });
        }
    }
    assert!(Eventually::wait(Duration::from_secs(3), || forwarder.pending() == Forwarder::PENDING_CAPACITY).await);

    let reply = forwarder.send(&InstanceId::new("spare"), FakeNode::request("fake_status", 5_000)).await;
    assert_eq!(reply, CallReply::Failed(CallFailure::Busy));
    assert_eq!(forwarder.pending(), Forwarder::PENDING_CAPACITY);
    let queued = registry.next(&InstanceId::new("spare"), Duration::from_millis(20)).await;
    assert_eq!(queued, Ok(None), "the refused call never reached the member queue");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_reply_with_another_member_id_is_refused() {
    let registry = Members::registry(&["a", "b"]);
    let forwarder = Forwarder::new_shared(Arc::clone(&registry));
    let queue = Arc::clone(&registry);
    let member =
        tokio::spawn(async move { queue.next(&InstanceId::new("a"), Duration::from_secs(5)).await.unwrap().unwrap() });
    let waiting = Arc::clone(&forwarder);
    let caller =
        tokio::spawn(async move { waiting.send(&InstanceId::new("a"), FakeNode::request("fake_a", 1_000)).await });
    let forwarded = member.await.unwrap();

    let wrong = forwarder.complete(forwarded.call, &InstanceId::new("b"), CallReply::Failed(CallFailure::Closed));
    assert!(!wrong, "a reply from another member does not complete the call");
    assert_eq!(forwarder.pending(), 1, "the call still waits");

    let right = forwarder.complete(forwarded.call, &InstanceId::new("a"), CallReply::Failed(CallFailure::Busy));
    assert!(right);
    assert_eq!(caller.await.unwrap(), CallReply::Failed(CallFailure::Busy));
}
