/// What one stand-in waypoint of a `LocatorList` holds.
#[derive(Clone, Copy)]
pub struct LocatorSpec {
    /// The actor an entity waypoint follows; `None` for a waypoint of another kind.
    pub actor: Option<i64>,
    pub visible: bool,
    /// `None` leaves the colour not set.
    pub color: Option<[f32; 4]>,
    pub position: [f32; 3],
    pub dimension: i32,
    pub authority: u8,
}

impl LocatorSpec {
    /// A visible, live entity waypoint of `actor` with no colour, at the origin of dimension 0.
    pub fn entity(actor: i64) -> Self {
        Self { actor: Some(actor), visible: true, color: None, position: [0.0; 3], dimension: 0, authority: 1 }
    }
}
