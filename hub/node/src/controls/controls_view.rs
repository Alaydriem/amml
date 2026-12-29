use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use amml_hub_protocol::{ControlState, InstanceControls, ServerMessage};

use crate::members::{ControlBounds, MemberControls};

// What one client was told last, so it hears only what changed. It holds no more than the registry does.
#[derive(Default)]
pub(crate) struct ControlsView {
    // the catalog of the registry that the last catalog message was made from
    catalog: Option<Vec<InstanceControls>>,
    // the instances in the last catalog message
    sent: HashSet<String>,
    states: HashMap<String, Vec<ControlState>>,
    cut_logged: bool,
}

impl ControlsView {
    pub fn new() -> Self {
        Self::default()
    }

    // the messages that bring the client up to `now`: the catalog when it changed, with the states of every instance
    // after it, else the states of the instances whose states changed
    pub fn update(&mut self, now: Vec<MemberControls>) -> Vec<ServerMessage> {
        let mut catalog = Vec::with_capacity(now.len());
        let mut states = Vec::with_capacity(now.len());
        for member in now {
            let id = member.id.to_string();
            states.push((id.clone(), member.states));
            catalog.push(InstanceControls { id, groups: member.groups });
        }
        let mut messages = Vec::new();
        // groups that are the same allocation compare at once, without a look at their icons
        let same = self.catalog.as_ref().is_some_and(|last| {
            last.len() == catalog.len()
                && last.iter().zip(&catalog).all(|(old, new)| {
                    old.id == new.id && (Arc::ptr_eq(&old.groups, &new.groups) || old.groups == new.groups)
                })
        });
        if !same {
            let mut instances = catalog.clone();
            if ControlBounds::cut_catalog(&mut instances) && !self.cut_logged {
                self.cut_logged = true;
                curia::warn!("the controls catalog is past its bound and was cut", {});
            }
            self.sent = instances.iter().map(|instance| instance.id.clone()).collect();
            self.states.clear();
            messages.push(ServerMessage::Catalog { instances });
            self.catalog = Some(catalog);
        }
        for (instance, states) in states {
            if self.sent.contains(&instance) && self.states.get(&instance) != Some(&states) {
                self.states.insert(instance.clone(), states.clone());
                messages.push(ServerMessage::State { instance, states });
            }
        }
        messages
    }
}
