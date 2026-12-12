//! `InstancePick`: which instances a call goes to.

use amml_hub::InstancePick;
use amml_hub_protocol::CallFailure;

fn ids(names: &[&str]) -> Vec<amml_hub::InstanceId> {
    names.iter().map(|name| amml_hub::InstanceId::new(*name)).collect()
}

#[test]
fn the_only_candidate_needs_no_name() {
    assert_eq!(InstancePick::resolve(None, &ids(&["a"]), true), Ok(ids(&["a"])));
}

#[test]
fn several_candidates_without_a_name_are_listed() {
    let Err(CallFailure::Bad(reason)) = InstancePick::resolve(None, &ids(&["a", "b"]), true) else {
        panic!("expected a refusal");
    };
    assert!(reason.contains("a, b"), "{reason}");
}

#[test]
fn no_candidate_is_not_found() {
    assert_eq!(InstancePick::resolve(None, &[], true), Err(CallFailure::NotFound));
    assert_eq!(InstancePick::resolve(Some("*"), &[], true), Err(CallFailure::NotFound));
}

#[test]
fn a_named_instance_must_be_a_candidate() {
    assert_eq!(InstancePick::resolve(Some("b"), &ids(&["a", "b"]), true), Ok(ids(&["b"])));
    assert!(matches!(InstancePick::resolve(Some("c"), &ids(&["a", "b"]), true), Err(CallFailure::Bad(_))));
}

#[test]
fn star_is_every_candidate_for_a_tool_and_a_refusal_otherwise() {
    assert_eq!(InstancePick::resolve(Some("*"), &ids(&["a", "b"]), true), Ok(ids(&["a", "b"])));
    assert!(matches!(InstancePick::resolve(Some("*"), &ids(&["a", "b"]), false), Err(CallFailure::Bad(_))));
}
