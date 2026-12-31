use amml_abi::{AmmlLocatorEntry, AmmlStatus, AmmlVec3};
use amml_runtime::{SavedWaypoint, WaypointTags};

use crate::{LoaderState, LocatorBarLayout, ObjectRead, UiFlags};

/// The waypoints of the locator bar of a local player, read from game memory: the one walk of the waypoint list,
/// which the `actor.locator_bar` area and the `ui.locator_bar_icon` event both use. It needs no hook. Beside the
/// entries of `LocatorBarLayout` it takes `ClientWaypoint.mPosition`, `ClientWaypoint.mDimension` and
/// `ClientWaypoint.mPositionAuthority`.
pub struct LocatorBarReader {
    layout: LocatorBarLayout,
    // The position (three floats), the dimension and the position authority byte inside `ClientWaypoint`.
    position: usize,
    dimension: usize,
    authority: usize,
}

impl LocatorBarReader {
    /// The most entries one read gives; further waypoints are left out.
    pub const CAPACITY: usize = WaypointTags::CAPACITY;

    /// The reader for the resolved entries; `None` when one is missing or the layout does not fit.
    pub fn from_state(state: &LoaderState) -> Option<Self> {
        let value = |name: &str| state.resolve(name).ok().and_then(|value| usize::try_from(value).ok());
        Some(Self {
            layout: LocatorBarLayout::from_state(state)?,
            position: value("ClientWaypoint.mPosition")?,
            dimension: value("ClientWaypoint.mDimension")?,
            authority: value("ClientWaypoint.mPositionAuthority")?,
        })
    }

    /// Writes the visible entity waypoints of the locator bar of `player` to `out`, in list order, and gives the
    /// number written: at most `out.len()` and at most `CAPACITY`. `NOT_READY` without a list and while the waypoint
    /// colours hold tags, `FAILED` when the list or a waypoint is not usable. `out` holds a result only for `Ok`. The
    /// positions are the game's floats, finite or not.
    ///
    /// # Safety
    /// `player` is 0 or the live local player, and the call is on the thread that changes its waypoint list.
    pub unsafe fn read(&self, player: usize, out: &mut [AmmlLocatorEntry]) -> Result<usize, AmmlStatus> {
        if UiFlags::load() & UiFlags::LOCATOR_TAGGED != 0 {
            return Err(AmmlStatus::NOT_READY);
        }
        let layout = &self.layout;
        // SAFETY: forwarded to the caller.
        let head = unsafe { Self::list_head(layout, player) }.ok_or(AmmlStatus::NOT_READY)?;
        let room = out.len().min(Self::CAPACITY);
        let mut written = 0;
        let visit = |waypoint: usize| {
            if written == room {
                return true;
            }
            // SAFETY: the walk gives only live waypoints.
            let Some(actor) = (unsafe { Self::actor_of(layout, waypoint) }) else { return true };
            // SAFETY: as above.
            let Some(entry) = (unsafe { self.entry_of(waypoint, actor) }) else { return false };
            out[written] = entry;
            written += 1;
            true
        };
        // SAFETY: `head` is the sentinel of the live waypoint list of the player (the caller's contract).
        let walked = unsafe { Self::walk(layout, head, visit) };
        if walked { Ok(written) } else { Err(AmmlStatus::FAILED) }
    }

    // The sentinel of the waypoint list of `player`; `None` for a null player or list.
    //
    // Safety: `player` is 0 or a live local player.
    pub(crate) unsafe fn list_head(layout: &LocatorBarLayout, player: usize) -> Option<usize> {
        // SAFETY: a non-null player is live; the list pointer is inside its `ClientLocatorBar`.
        unsafe { ObjectRead::pointer(player, layout.bar.checked_add(layout.list_head)?) }
    }

    // Calls `visit` with each visible waypoint of the list with the sentinel `head`, in list order. False when a node
    // is not usable, the list is longer than `MAX_NODES`, or `visit` gave false, which ends the walk.
    //
    // Safety: `head` is the sentinel node of a live, circular list whose nodes hold waypoints that stay alive for
    // the call.
    pub(crate) unsafe fn walk(layout: &LocatorBarLayout, head: usize, mut visit: impl FnMut(usize) -> bool) -> bool {
        // SAFETY: the sentinel is a live node; the next pointer is its first member.
        let Some(mut node) = (unsafe { ObjectRead::pointer(head, LocatorBarLayout::NODE_NEXT) }) else { return false };
        let mut walked = 0;
        while node != head {
            walked += 1;
            if walked > LocatorBarLayout::MAX_NODES {
                return false;
            }
            // SAFETY: `node` is a live list node holding a next pointer and a `unique_ptr<ClientWaypoint>`.
            let next = unsafe { ObjectRead::pointer(node, LocatorBarLayout::NODE_NEXT) };
            // SAFETY: as above.
            let waypoint = unsafe { ObjectRead::value::<usize>(node, layout.node_waypoint) };
            let Some(next) = next else { return false };
            if let Some(waypoint) = waypoint.filter(|waypoint| *waypoint != 0) {
                // SAFETY: the node holds a live waypoint; the visible flag is inside it.
                let visible = unsafe { ObjectRead::value::<u8>(waypoint, layout.visible) };
                if visible.is_some_and(|visible| visible != 0) && !visit(waypoint) {
                    return false;
                }
            }
            node = next;
        }
        true
    }

    // The bytes of the `optional<mce::Color>` of a waypoint.
    //
    // Safety: `waypoint` is a live `ClientWaypoint`.
    pub(crate) unsafe fn color_of(
        layout: &LocatorBarLayout,
        waypoint: usize,
    ) -> Option<[u8; SavedWaypoint::COLOR_BYTES]> {
        // SAFETY: the colour bytes are inside the waypoint.
        unsafe { ObjectRead::value(waypoint, layout.color) }
    }

    // The actor of a waypoint that is a `ClientEntityWaypoint`; `None` for another kind.
    //
    // Safety: `waypoint` is a live `ClientWaypoint`.
    pub(crate) unsafe fn actor_of(layout: &LocatorBarLayout, waypoint: usize) -> Option<i64> {
        // SAFETY: a waypoint starts with its vtable pointer.
        let vtable = unsafe { ObjectRead::value::<usize>(waypoint, 0) }?;
        if vtable != layout.entity_vtable {
            return None;
        }
        // SAFETY: the vtable matched, so the object is a `ClientEntityWaypoint` that holds the id at `actor_id`.
        unsafe { ObjectRead::value::<i64>(waypoint, layout.actor_id) }
    }

    // The entry of the live entity waypoint `waypoint` that follows `actor`.
    //
    // Safety: `waypoint` is a live `ClientWaypoint`.
    unsafe fn entry_of(&self, waypoint: usize, actor: i64) -> Option<AmmlLocatorEntry> {
        // SAFETY: the waypoint is live, and the colour, position, dimension and authority byte are inside it.
        let (color, position, dimension, authority) = unsafe {
            (
                Self::color_of(&self.layout, waypoint)?,
                ObjectRead::value::<[f32; 3]>(waypoint, self.position)?,
                ObjectRead::value::<i32>(waypoint, self.dimension)?,
                ObjectRead::value::<u8>(waypoint, self.authority)?,
            )
        };
        let [x, y, z] = position;
        Some(AmmlLocatorEntry {
            actor,
            position: AmmlVec3 { x, y, z },
            dimension,
            color: SavedWaypoint::new(waypoint, color, Some(actor)).vanilla_packed(),
            live: u32::from(authority != 0),
        })
    }
}
