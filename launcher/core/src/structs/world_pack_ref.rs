use crate::{PackKind, PackPlace};

// A pack a world lists in its `world_*_packs.json`. `place` is `None` when no pack with that UUID is found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorldPackRef {
    pub uuid: String,
    pub version: [u32; 3],
    pub kind: PackKind,
    pub place: Option<PackPlace>,
}
