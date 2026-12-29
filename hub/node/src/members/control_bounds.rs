use std::sync::Arc;

use amml_hub_protocol::{ControlGroup, ControlSpec, ControlState, InstanceControls};

// What the hub keeps of the controls a member sends. A member is not trusted to hold these bounds itself. Text lengths
// are in characters. A group or a control past a count or a text bound is dropped; an icon past its bound is left out.
pub struct ControlBounds;

impl ControlBounds {
    pub const MAX_GROUPS: usize = 64;
    pub const MAX_CONTROLS_PER_GROUP: usize = 64;
    // of one instance, over all its groups
    pub const MAX_CONTROLS: usize = 1024;
    pub const MAX_ID_CHARS: usize = 32;
    pub const MAX_LABEL_CHARS: usize = 40;
    // the launcher's control ids and labels hold an instance name
    pub const MAX_LAUNCHER_CHARS: usize = 96;
    pub const LAUNCHER_MOD: &'static str = "launcher";
    // `@scope/name`, with a scope and a name of 64 characters each
    pub const MAX_MOD_ID_CHARS: usize = 130;
    pub const MAX_NAME_CHARS: usize = 64;
    // of the control named in a posted state
    pub const MAX_STATE_CONTROL_CHARS: usize = 96;
    pub const MAX_SVG_BYTES: usize = 8 * 1024;
    // all icons of one instance: the SVG texts and the PNG files
    pub const MAX_ICON_BYTES: usize = 1024 * 1024;
    // the instances of one catalog message, as JSON
    pub const MAX_CATALOG_BYTES: usize = 8 * 1024 * 1024;

    // cuts the groups of one instance to the bounds; true when something was dropped
    pub fn cut_groups(groups: &mut Vec<ControlGroup>) -> bool {
        let mut dropped = false;
        let mut controls_left = Self::MAX_CONTROLS;
        let mut icons_left = Self::MAX_ICON_BYTES;
        let mut kept = Vec::new();
        for mut group in std::mem::take(groups) {
            if kept.len() == Self::MAX_GROUPS
                || !Self::fits(&group.mod_id, Self::MAX_MOD_ID_CHARS)
                || !Self::fits(&group.name, Self::MAX_NAME_CHARS)
            {
                dropped = true;
                continue;
            }
            let sent = group.controls.len();
            let (id, label) = if group.mod_id == Self::LAUNCHER_MOD {
                (Self::MAX_LAUNCHER_CHARS, Self::MAX_LAUNCHER_CHARS)
            } else {
                (Self::MAX_ID_CHARS, Self::MAX_LABEL_CHARS)
            };
            group.controls.retain(|control| Self::fits(&control.id, id) && Self::fits(&control.label, label));
            group.controls.truncate(Self::MAX_CONTROLS_PER_GROUP.min(controls_left));
            dropped |= group.controls.len() != sent;
            if group.controls.is_empty() {
                continue;
            }
            controls_left -= group.controls.len();
            // the PNG is base64 text: four characters for three bytes of the file
            let png = group.icon_png.as_ref().map_or(0, |text| text.len() / 4 * 3);
            dropped |= !Self::take_icon(&mut group.icon_png, png, usize::MAX, &mut icons_left);
            for control in &mut group.controls {
                dropped |= !Self::cut_control(control, &mut icons_left);
            }
            kept.push(group);
        }
        *groups = kept;
        dropped
    }

    // cuts a catalog to `MAX_CATALOG_BYTES`; true when something was left out. The instances count in their order: one
    // that does not fit goes without its icons, and is left out when it still does not fit
    pub fn cut_catalog(instances: &mut Vec<InstanceControls>) -> bool {
        let mut left = Self::MAX_CATALOG_BYTES;
        let mut cut = false;
        instances.retain_mut(|instance| {
            let mut size = Self::json_bytes(instance);
            if size > left {
                cut = true;
                let groups: &mut Vec<ControlGroup> = Arc::make_mut(&mut instance.groups);
                Self::strip_icons(groups);
                size = Self::json_bytes(instance);
            }
            let fits = size <= left;
            if fits {
                left -= size;
            }
            fits
        });
        cut
    }

    fn strip_icons(groups: &mut [ControlGroup]) {
        for group in groups {
            group.icon_png = None;
            for control in &mut group.controls {
                control.icon = None;
                control.icon_on = None;
            }
        }
    }

    // past every bound when it cannot be written
    fn json_bytes(instance: &InstanceControls) -> usize {
        serde_json::to_vec(instance).map_or(usize::MAX, |json| json.len())
    }

    // drops the states that name a mod or a control past the bounds; true when one was dropped
    pub fn cut_states(states: &mut Vec<ControlState>) -> bool {
        let sent = states.len();
        states.retain(|state| {
            Self::fits(&state.mod_id, Self::MAX_MOD_ID_CHARS)
                && Self::fits(&state.control, Self::MAX_STATE_CONTROL_CHARS)
        });
        states.len() != sent
    }

    // false when an icon, the target or the colour was left out
    fn cut_control(control: &mut ControlSpec, icons_left: &mut usize) -> bool {
        let mut whole = true;
        for icon in [&mut control.icon, &mut control.icon_on] {
            let bytes = icon.as_ref().map_or(0, String::len);
            whole &= Self::take_icon(icon, bytes, Self::MAX_SVG_BYTES, icons_left);
        }
        if control.target.as_deref().is_some_and(|target| !Self::fits(target, Self::MAX_LAUNCHER_CHARS)) {
            control.target = None;
            whole = false;
        }
        if control.accent.as_deref().is_some_and(|accent| !Self::is_colour(accent)) {
            control.accent = None;
            whole = false;
        }
        whole
    }

    // keeps the icon when it is within `most` and what is left for the instance; false when it was left out
    fn take_icon(icon: &mut Option<String>, bytes: usize, most: usize, left: &mut usize) -> bool {
        if icon.is_none() {
            return true;
        }
        if bytes > most || bytes > *left {
            *icon = None;
            return false;
        }
        *left -= bytes;
        true
    }

    fn fits(text: &str, chars: usize) -> bool {
        text.chars().nth(chars).is_none()
    }

    // `#RRGGBB`
    fn is_colour(text: &str) -> bool {
        text.strip_prefix('#').is_some_and(|hex| hex.len() == 6 && hex.bytes().all(|byte| byte.is_ascii_hexdigit()))
    }
}
