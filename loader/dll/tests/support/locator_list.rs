use amml_data::{EntryKind, Resolved};

use super::{Harness, LocatorSpec};

// The vtables of the stand-in waypoints; the loader tells an entity waypoint by the first one.
static ENTITY_VTABLE: [u64; 4] = [1; 4];
static PLAIN_VTABLE: [u64; 4] = [2; 4];

/// A stand-in waypoint list in leaked memory: a sentinel and one node for each waypoint.
pub struct LocatorList {
    pub sentinel: usize,
    pub nodes: Vec<usize>,
}

impl LocatorList {
    const NODE_WAYPOINT_AT: usize = 0x10;
    const POSITION_AT: usize = 0x08;
    const DIMENSION_AT: usize = 0x14;
    const COLOR_AT: usize = 0x18;
    const ENGAGED_AT: usize = 0x28;
    const VISIBLE_AT: usize = 0x30;
    const AUTHORITY_AT: usize = 0x31;
    const ACTOR_AT: usize = 0x38;
    const WORDS: usize = 16;

    /// The entries of the stand-in waypoints, with the locator bar at `bar_at` of the player and the list pointer at
    /// `list_head_at` of the bar; `without` names entries to leave out. `ClientInstance.getLocalPlayer` is not in them.
    pub fn entries(bar_at: u64, list_head_at: u64, without: &[&str]) -> Vec<(&'static str, Resolved)> {
        let resolved = |kind, value: u64| Resolved { kind, value, recipes_agreeing: 2 };
        let field = |value: usize| resolved(EntryKind::Field, value as u64);
        let vtable = std::ptr::from_ref(&ENTITY_VTABLE).addr() as u64 - Harness::BASE;
        [
            ("LocalPlayer.mClientLocatorBar", resolved(EntryKind::Field, bar_at)),
            ("ClientLocatorBar.listHead", resolved(EntryKind::Field, list_head_at)),
            ("ClientLocatorBar.nodeWaypoint", field(Self::NODE_WAYPOINT_AT)),
            ("ClientWaypoint.mColor", field(Self::COLOR_AT)),
            ("ClientWaypoint.mColorEngaged", field(Self::ENGAGED_AT)),
            ("ClientWaypoint.mVisible", field(Self::VISIBLE_AT)),
            ("ClientWaypoint.mPosition", field(Self::POSITION_AT)),
            ("ClientWaypoint.mDimension", field(Self::DIMENSION_AT)),
            ("ClientWaypoint.mPositionAuthority", field(Self::AUTHORITY_AT)),
            ("ClientEntityWaypoint.vtable", resolved(EntryKind::Global, vtable)),
            ("ClientEntityWaypoint.mActorId", field(Self::ACTOR_AT)),
        ]
        .into_iter()
        .filter(|(name, _)| !without.contains(name))
        .collect()
    }

    pub fn new(specs: &[LocatorSpec]) -> Self {
        let sentinel = Self::leak();
        let mut previous = sentinel;
        let mut nodes = Vec::new();
        for spec in specs {
            let node = Self::leak();
            Self::write(node, Self::NODE_WAYPOINT_AT, Self::waypoint(spec));
            Self::write(previous, 0, node);
            previous = node;
            nodes.push(node);
        }
        Self::write(previous, 0, sentinel);
        Self { sentinel, nodes }
    }

    /// Makes the node at `index` point to `next`.
    pub fn link(&self, index: usize, next: usize) {
        Self::write(self.nodes[index], 0, next);
    }

    /// A stand-in player whose locator bar at `bar_at + list_head_at` holds this list.
    pub fn player(&self, bar_at: usize, list_head_at: usize) -> usize {
        let player = Self::leak();
        Self::write(player, bar_at + list_head_at, self.sentinel);
        player
    }

    fn waypoint(spec: &LocatorSpec) -> usize {
        let waypoint = Self::leak();
        let vtable = if spec.actor.is_some() { &ENTITY_VTABLE } else { &PLAIN_VTABLE };
        Self::write(waypoint, 0, std::ptr::from_ref(vtable).expose_provenance());
        Self::write(waypoint, Self::POSITION_AT, spec.position);
        Self::write(waypoint, Self::DIMENSION_AT, spec.dimension);
        // A colour that is not set keeps bytes in its lanes, as the game's optional does.
        Self::write(waypoint, Self::COLOR_AT, spec.color.unwrap_or([0.5; 4]));
        Self::write(waypoint, Self::ENGAGED_AT, u8::from(spec.color.is_some()));
        Self::write(waypoint, Self::VISIBLE_AT, u8::from(spec.visible));
        Self::write(waypoint, Self::AUTHORITY_AT, spec.authority);
        Self::write(waypoint, Self::ACTOR_AT, spec.actor.unwrap_or(0));
        waypoint
    }

    fn leak() -> usize {
        Box::leak(Box::new([0u64; Self::WORDS])).as_mut_ptr().expose_provenance()
    }

    fn write<T: Copy>(base: usize, offset: usize, value: T) {
        // SAFETY: the stand-in memory is leaked, `WORDS` words, and every write is inside it.
        unsafe { std::ptr::with_exposed_provenance_mut::<T>(base + offset).write_unaligned(value) };
    }
}
