//! What the registry keeps of the controls a member sends.

use std::sync::Arc;

use amml_hub::{InstanceId, MemberInfo, MemberRegistry};
use amml_hub_protocol::{ControlGroup, ControlKind, ControlSpec, NodeCatalog};

use crate::support::FakeNode;

struct Fixture;

impl Fixture {
    fn group(mod_id: &str, controls: Vec<ControlSpec>) -> ControlGroup {
        ControlGroup { mod_id: mod_id.to_owned(), name: mod_id.to_owned(), icon_png: None, controls }
    }

    fn specs(count: usize) -> Vec<ControlSpec> {
        (0..count).map(|index| FakeNode::spec(&index.to_string(), ControlKind::Button)).collect()
    }

    // the groups the registry holds of a member that registers with `groups`
    fn held(groups: Vec<ControlGroup>) -> Vec<ControlGroup> {
        let registry = MemberRegistry::new();
        let catalog = NodeCatalog { mods: Vec::new(), controls: groups };
        registry.register(MemberInfo::new(InstanceId::new("beta"), 1, false, catalog)).unwrap();
        registry.groups(&InstanceId::new("beta")).to_vec()
    }
}

#[test]
fn the_registry_cuts_the_count_of_the_controls_of_a_member() {
    let held = Fixture::held(vec![Fixture::group("a", Fixture::specs(65))]);
    assert_eq!(held[0].controls.len(), 64);

    let groups = (0..65).map(|index| Fixture::group(&index.to_string(), Fixture::specs(1))).collect();
    assert_eq!(Fixture::held(groups).len(), 64);

    let groups = (0..17).map(|index| Fixture::group(&index.to_string(), Fixture::specs(64))).collect();
    let held = Fixture::held(groups);
    assert_eq!(held.iter().map(|group| group.controls.len()).sum::<usize>(), 1024);
}

#[test]
fn the_registry_drops_controls_with_long_texts_and_allows_the_launcher_longer_ones() {
    let text = |length: usize| "\u{e9}".repeat(length);
    let spec = |id: usize, label: usize| {
        let mut spec = FakeNode::spec(&text(id), ControlKind::Button);
        spec.label = text(label);
        spec
    };
    let controls = vec![spec(32, 40), spec(33, 1), spec(1, 41), spec(96, 96)];

    let named = |mod_id: usize, name: usize| {
        let mut group = Fixture::group(&text(mod_id), controls.clone());
        group.name = text(name);
        group
    };
    let held = Fixture::held(vec![
        Fixture::group("fake", controls.clone()),
        Fixture::group("launcher", controls.clone()),
        named(130, 64),
        named(131, 1),
        named(1, 65),
    ]);

    assert_eq!(held.len(), 3);
    assert_eq!(held[0].controls, [controls[0].clone()]);
    assert_eq!(held[1].controls, controls);
    assert_eq!(held[2].mod_id, text(130));
}

#[test]
fn the_registry_leaves_out_icons_and_colours_of_controls_past_a_bound() {
    let svg = |length: usize| Some("x".repeat(length));
    let mut first = FakeNode::spec("first", ControlKind::Button);
    first.icon = svg(8 * 1024);
    first.icon_on = svg(8 * 1024 + 1);
    first.accent = Some("#FF8266".to_owned());
    let mut second = FakeNode::spec("second", ControlKind::Button);
    second.accent = Some("url(x)".to_owned());

    let held = Fixture::held(vec![Fixture::group("fake", vec![first.clone(), second])]);

    assert_eq!(held[0].controls[0].icon, first.icon);
    assert_eq!(held[0].controls[0].icon_on, None);
    assert_eq!(held[0].controls[0].accent, first.accent);
    assert_eq!(held[0].controls[1].accent, None);

    // all icons of one instance together
    let mut controls = Fixture::specs(64);
    for control in &mut controls {
        control.icon = svg(8 * 1024);
    }
    let groups = vec![
        Fixture::group("a", controls.clone()),
        Fixture::group("b", controls.clone()),
        Fixture::group("c", controls),
    ];
    let held = Fixture::held(groups);
    let kept = held.iter().flat_map(|group| &group.controls).filter(|control| control.icon.is_some()).count();
    assert_eq!(kept, 128);
}

#[test]
fn the_registry_bounds_the_target_of_a_control_like_a_launcher_id() {
    let target = |length: usize| Some("\u{e9}".repeat(length));
    let mut kept = FakeNode::spec("launch_default", ControlKind::Toggle);
    kept.target = target(96);
    let mut long = FakeNode::spec("other", ControlKind::Toggle);
    long.target = target(97);

    let held = Fixture::held(vec![Fixture::group("launcher", vec![kept.clone(), long])]);

    assert_eq!(held[0].controls.len(), 2);
    assert_eq!(held[0].controls[0].target, kept.target);
    assert_eq!(held[0].controls[1].target, None);
}

#[test]
fn the_registry_bounds_a_new_catalog_of_controls_too() {
    let registry = MemberRegistry::new();
    let id = InstanceId::new("beta");
    registry.register(MemberInfo::new(id.clone(), 1, false, FakeNode::catalog(&["ping"]))).unwrap();

    let catalog = NodeCatalog { mods: Vec::new(), controls: vec![Fixture::group("a", Fixture::specs(65))] };
    assert!(registry.set_catalog(&id, catalog));

    assert_eq!(registry.groups(&id)[0].controls.len(), 64);
}

#[test]
fn the_registry_drops_states_of_controls_with_long_names() {
    let registry = MemberRegistry::new();
    let id = InstanceId::new("beta");
    registry.register(MemberInfo::new(id.clone(), 1, false, FakeNode::catalog(&["ping"]))).unwrap();
    let state = |mod_id: usize, control: usize| {
        let mut state = FakeNode::state(&"c".repeat(control), "1");
        state.mod_id = "m".repeat(mod_id);
        state
    };

    assert!(registry.set_states(&id, vec![state(130, 96), state(131, 1), state(1, 97)]));

    assert_eq!(registry.states(&id), [state(130, 96)]);
}

#[test]
fn the_registry_shares_the_controls_and_does_not_copy_them() {
    let registry = MemberRegistry::new();
    let id = InstanceId::new("beta");
    let catalog = FakeNode::controls(&[("record", ControlKind::Toggle)]);
    registry.register(MemberInfo::new(id.clone(), 1, false, catalog)).unwrap();
    let before = registry.controls().remove(0).groups;

    registry.set_states(&id, vec![FakeNode::state("record", "1")]);

    assert!(Arc::ptr_eq(&before, &registry.controls()[0].groups));
    assert!(Arc::ptr_eq(&before, &registry.groups(&id)));
    // the member list carries no second copy
    assert!(registry.list()[0].catalog.controls.is_empty());
}
