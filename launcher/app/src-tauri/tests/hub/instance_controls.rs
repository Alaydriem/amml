use super::fake_launcher_port::FakeLauncherPort;
use amml_hub::LocalNode;
use amml_hub_protocol::{CallBody, CallFailure, CallReply, CallRequest, ControlPress, ControlSpec, ControlState};
use amml_launcher_app_lib::hub::LauncherNode;
use amml_launcher_core::LaunchState;
use std::sync::{Arc, Barrier};
use std::thread::sleep;
use std::time::{Duration, Instant};

const STARTING: &str = include_str!("../../src/hub/symbols/launch_starting.svg");

fn node(port: FakeLauncherPort) -> (LauncherNode<FakeLauncherPort>, Arc<FakeLauncherPort>) {
    let port = Arc::new(port);
    (LauncherNode::new(Arc::clone(&port)), port)
}

fn port() -> FakeLauncherPort {
    FakeLauncherPort::new(
        vec![
            FakeLauncherPort::view("Play", "C:\\x\\play", true),
            FakeLauncherPort::view("Other", "C:\\x\\other", false),
        ],
        Ok(LaunchState::NoWindow { pid: 1 }),
    )
}

fn press(node: &LauncherNode<FakeLauncherPort>, control: &str) -> CallReply {
    node.control_version();
    node.call(CallRequest {
        module: "launcher".to_owned(),
        name: control.to_owned(),
        body: CallBody::Control(ControlPress { mod_id: "launcher".to_owned(), control: control.to_owned(), step: 0 }),
        deadline_ms: 0,
    })
}

fn state(node: &LauncherNode<FakeLauncherPort>, control: &str) -> ControlState {
    node.control_version();
    node.control_states().into_iter().find(|state| state.control == control).unwrap()
}

fn controls(node: &LauncherNode<FakeLauncherPort>) -> Vec<ControlSpec> {
    node.catalog_version();
    node.catalog().controls.remove(0).controls
}

fn control(node: &LauncherNode<FakeLauncherPort>, id: &str) -> ControlSpec {
    controls(node).into_iter().find(|control| control.id == id).unwrap()
}

// the launch runs on its own thread
fn until(what: impl Fn() -> bool) {
    let end = Instant::now() + Duration::from_secs(5);
    while !what() {
        assert!(Instant::now() < end, "it did not happen in time");
        sleep(Duration::from_millis(5));
    }
}

#[test]
fn a_running_instance_is_on_with_the_text_running() {
    let (node, _) = node(port());

    let running = state(&node, "launch:Play");
    let stopped = state(&node, "launch:Other");

    assert!(running.on && running.available);
    assert_eq!(running.text.as_deref(), Some("Running"));
    assert!(!stopped.on && stopped.available);
    assert_eq!(stopped.text.as_deref(), Some("Stopped"));
}

#[test]
fn a_launch_in_flight_shows_starting() {
    let (node, port) = node(port().with_default("Other"));
    let release = port.hold();
    let before = node.control_version();

    assert_eq!(press(&node, "launch:Other"), CallReply::Done);

    for id in ["launch:Other", "launch_default"] {
        let starting = state(&node, id);
        assert_eq!(starting.text.as_deref(), Some("Starting"), "{id}");
        assert!(!starting.on);
    }
    let during = node.control_version();
    assert_ne!(during, before);

    // the launch ends with no game, as a failed one does
    release.send(()).unwrap();
    until(|| state(&node, "launch:Other").text.as_deref() == Some("Stopped"));
    assert_ne!(node.control_version(), during);
}

#[test]
fn a_launch_in_flight_uses_the_starting_symbol() {
    let (node, port) = node(port());
    let release = port.hold();
    let idle = control(&node, "launch:Other").icon;
    let before = node.catalog_version();

    press(&node, "launch:Other");

    assert_eq!(control(&node, "launch:Other").icon.as_deref(), Some(STARTING));
    assert_eq!(control(&node, "launch:Play").icon, idle);
    let during = node.catalog_version();
    assert_ne!(during, before);

    release.send(()).unwrap();
    until(|| control(&node, "launch:Other").icon == idle);
    assert_ne!(node.catalog_version(), during);
}

#[test]
fn a_press_in_flight_does_not_launch_again() {
    let (node, port) = node(port().with_default("Other"));
    let release = port.hold();

    assert_eq!(press(&node, "launch:Other"), CallReply::Done);
    until(|| !port.launched().is_empty());
    assert_eq!(press(&node, "launch:Other"), CallReply::Done);
    assert_eq!(press(&node, "launch_default"), CallReply::Done);

    assert_eq!(port.launched(), ["Other"]);
    release.send(()).unwrap();
}

#[test]
fn a_deleted_default_instance_is_unavailable_and_launches_nothing() {
    for port_under_test in [port().with_default("Gone"), port()] {
        let (node, port) = node(port_under_test);

        let default = state(&node, "launch_default");
        let reply = press(&node, "launch_default");

        assert!(!default.available && !default.on);
        assert_eq!(default.text, None);
        assert_eq!(reply, CallReply::Failed(CallFailure::NotFound));
        sleep(Duration::from_millis(50));
        assert!(port.launched().is_empty());
    }
}

#[test]
fn the_default_control_names_the_control_of_the_default_instance() {
    let (node, port) = node(port().with_default("Other"));

    assert_eq!(control(&node, "launch_default").target.as_deref(), Some("launch:Other"));
    assert_eq!(control(&node, "launch:Other").target, None);

    for (default, target) in [(Some("Play"), Some("launch:Play")), (Some("Gone"), None), (None, None)] {
        port.set_default(default);
        let before = node.catalog_version();
        // a press reads the list at once
        press(&node, "other");

        assert_eq!(control(&node, "launch_default").target.as_deref(), target, "{default:?}");
        if default != Some("Gone") {
            continue;
        }
        assert_ne!(node.catalog_version(), before);
    }
}

#[test]
fn a_press_on_a_running_instance_does_not_launch_again() {
    let (node, port) = node(port().with_default("Play"));

    let default = state(&node, "launch_default");
    assert!(default.on);
    assert_eq!(default.text.as_deref(), Some("Running"));
    assert_eq!(press(&node, "launch:Play"), CallReply::Done);
    assert_eq!(press(&node, "launch_default"), CallReply::Done);

    sleep(Duration::from_millis(50));
    assert!(port.launched().is_empty());
}

#[test]
fn a_press_on_an_unknown_control_launches_nothing() {
    let (node, port) = node(port());

    assert_eq!(press(&node, "launch:Missing"), CallReply::Failed(CallFailure::NotFound));
    assert_eq!(press(&node, "other"), CallReply::Failed(CallFailure::NotFound));

    sleep(Duration::from_millis(50));
    assert!(port.launched().is_empty());
}

#[test]
fn a_long_name_cuts_the_label_and_keeps_the_id() {
    let name = "n".repeat(120);
    let views = vec![FakeLauncherPort::view(&name, "C:\\x\\long", false)];
    let (node, _) = node(FakeLauncherPort::new(views, Ok(LaunchState::NoWindow { pid: 1 })));

    let long = control(&node, &format!("launch:{name}"));

    assert_eq!(long.label, "n".repeat(96));
}

#[test]
fn instances_past_one_group_are_left_out_and_the_default_stays() {
    let views = (0..80).map(|at| FakeLauncherPort::view(&format!("i{at:02}"), "C:\\x\\i", false)).collect();
    let (node, port) = node(FakeLauncherPort::new(views, Ok(LaunchState::NoWindow { pid: 1 })).with_default("i79"));

    let listed = controls(&node);

    assert_eq!(listed.len(), 64);
    assert_eq!(listed[0].id, "launch_default");
    assert_eq!(node.control_states().len(), 64);
    // the default instance has no control of its own, and the default control still starts it
    assert!(state(&node, "launch_default").available);
    assert_eq!(press(&node, "launch_default"), CallReply::Done);
    until(|| port.launched() == ["i79"]);
}

#[test]
fn with_no_client_possible_the_instances_are_not_listed() {
    let (node, port) = node(port());
    port.want_controls(false);

    node.catalog_version();
    node.catalog();
    node.control_version();

    assert_eq!(port.listed(), 0);
    port.want_controls(true);
    assert_eq!(state(&node, "launch:Play").text.as_deref(), Some("Running"));
}

#[test]
fn presses_of_one_instance_at_the_same_moment_are_all_done_and_launch_once() {
    let (node, port) = node(port());
    let release = port.hold();
    node.control_version();
    let together = Barrier::new(8);

    let replies: Vec<CallReply> = std::thread::scope(|scope| {
        let presses: Vec<_> = (0..8)
            .map(|_| {
                scope.spawn(|| {
                    together.wait();
                    press(&node, "launch:Other")
                })
            })
            .collect();
        presses.into_iter().map(|press| press.join().unwrap()).collect()
    });

    assert!(replies.iter().all(|reply| *reply == CallReply::Done), "{replies:?}");
    until(|| !port.launched().is_empty());
    assert_eq!(port.launched(), ["Other"]);
    release.send(()).unwrap();
}
