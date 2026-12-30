use crate::AmmlVec3;

/// One waypoint of the locator bar that `locator_bar` found: the unique id of its actor, the position and dimension
/// the waypoint holds, its colour as `0xAARRGGBB`, and whether the position is live.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AmmlLocatorEntry {
    pub actor: i64,
    pub position: AmmlVec3,
    pub dimension: i32,
    pub color: u32,
    /// 1 when the position follows the actor, 0 when it can be old.
    pub live: u32,
}

const _: () = assert!(core::mem::size_of::<AmmlLocatorEntry>() == 32);
