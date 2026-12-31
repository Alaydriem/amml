use amml_abi::{AmmlLocatorEntry, AmmlVec3};

use crate::{ActorUniqueId, Rgba, Vec3};

/// One waypoint of the locator bar that `LocalPlayer::locator_bar` found: its actor, the position and dimension the
/// waypoint holds, its colour, and whether the position is live.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LocatorEntry {
    pub actor: ActorUniqueId,
    pub position: Vec3,
    pub dimension: i32,
    pub color: Rgba,
    /// True when the position follows the actor. False means that the position can be minutes old, that the game
    /// sends a new one after about 4 degrees of change in direction, and that the direction stays about right.
    pub live: bool,
}

impl From<AmmlLocatorEntry> for LocatorEntry {
    fn from(entry: AmmlLocatorEntry) -> Self {
        let [a, r, g, b] = entry.color.to_be_bytes();
        Self {
            actor: ActorUniqueId(entry.actor),
            position: Vec3::from(entry.position),
            dimension: entry.dimension,
            color: Rgba { r, g, b, a },
            live: entry.live != 0,
        }
    }
}

impl From<LocatorEntry> for AmmlLocatorEntry {
    fn from(entry: LocatorEntry) -> Self {
        let Rgba { r, g, b, a } = entry.color;
        Self {
            actor: entry.actor.0,
            position: AmmlVec3 { x: entry.position.x, y: entry.position.y, z: entry.position.z },
            dimension: entry.dimension,
            color: u32::from_be_bytes([a, r, g, b]),
            live: u32::from(entry.live),
        }
    }
}
