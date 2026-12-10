use amml_runtime::{CapOutcome, RefreshCap};
use serde_json::Value;

fn capped(answer: &str) -> Value {
    match RefreshCap::apply(answer.as_bytes()) {
        CapOutcome::Capped(bytes) => serde_json::from_slice(&bytes).unwrap(),
        other => panic!("expected Capped, got {other:?}"),
    }
}

#[test]
fn caps_every_nested_policy() {
    let answer = r#"{"result":{"layoutStructure":{"refreshPolicy":{"timeToLiveInSeconds":86400,"minRefreshDelayInSeconds":5},"body":{"fabs":[{"refreshPolicy":{"timeToLiveInSeconds":86400}},{"refreshPolicy":{"timeToLiveInSeconds":3}}]}}}}"#;

    let root = capped(answer);

    let layout = &root["result"]["layoutStructure"];
    assert_eq!(layout["refreshPolicy"]["timeToLiveInSeconds"], 5);
    assert_eq!(layout["refreshPolicy"]["minRefreshDelayInSeconds"], 5);
    assert_eq!(layout["body"]["fabs"][0]["refreshPolicy"]["timeToLiveInSeconds"], 5);
    assert_eq!(layout["body"]["fabs"][1]["refreshPolicy"]["timeToLiveInSeconds"], 3);
}

#[test]
fn leaves_an_answer_with_nothing_to_cap_unchanged() {
    let short = r#"{"refreshPolicy":{"timeToLiveInSeconds":5},"fabs":[{"refreshPolicy":{"timeToLiveInSeconds":0}}]}"#;

    assert_eq!(RefreshCap::apply(short.as_bytes()), CapOutcome::Unchanged);
    assert_eq!(RefreshCap::apply(br#"{"a":1}"#), CapOutcome::Unchanged);
}

#[test]
fn not_json_is_reported_and_left_alone() {
    for body in [&b"<html>"[..], b"", b"{\"a\":"] {
        assert_eq!(RefreshCap::apply(body), CapOutcome::NotJson, "{body:?}");
    }
}

#[test]
fn a_ttl_that_is_not_a_number_is_left_alone() {
    let answer = r#"{"refreshPolicy":{"timeToLiveInSeconds":"86400"}}"#;

    assert_eq!(RefreshCap::apply(answer.as_bytes()), CapOutcome::Unchanged);
}
