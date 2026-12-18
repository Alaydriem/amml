use amml::{EntryFlowDetours, ServerListRedirect};

const BASE: &str = "http://127.0.0.1:5000";

#[test]
fn outside_evaluate_the_value_is_unchanged() {
    ServerListRedirect::set_base(Some(BASE.to_string()));
    assert_eq!(EntryFlowDetours::chosen_value(1), 1);
    ServerListRedirect::set_base(None);
}

#[test]
fn inside_evaluate_without_a_source_the_value_is_unchanged() {
    ServerListRedirect::set_base(None);
    assert_eq!(EntryFlowDetours::within_evaluate(|| EntryFlowDetours::chosen_value(1)), 1);
}

#[test]
fn inside_evaluate_with_a_source_the_value_is_2() {
    ServerListRedirect::set_base(Some(BASE.to_string()));
    assert_eq!(EntryFlowDetours::within_evaluate(|| EntryFlowDetours::chosen_value(1)), 2);
    assert_eq!(EntryFlowDetours::chosen_value(1), 1, "the mark ends with the call");
    ServerListRedirect::set_base(None);
}

#[test]
fn another_thread_is_not_inside_evaluate() {
    ServerListRedirect::set_base(Some(BASE.to_string()));
    let other =
        EntryFlowDetours::within_evaluate(|| std::thread::spawn(|| EntryFlowDetours::chosen_value(1)).join().unwrap());
    assert_eq!(other, 1);
    ServerListRedirect::set_base(None);
}

#[test]
fn the_mark_ends_when_the_call_unwinds() {
    ServerListRedirect::set_base(Some(BASE.to_string()));
    let unwound = std::panic::catch_unwind(|| EntryFlowDetours::within_evaluate(|| panic!("game call failed")));
    assert!(unwound.is_err());
    assert_eq!(EntryFlowDetours::chosen_value(1), 1);
    ServerListRedirect::set_base(None);
}
