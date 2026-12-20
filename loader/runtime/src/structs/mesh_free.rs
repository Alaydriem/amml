use super::MeshKey;
use crate::MeshKind;

/// One game mesh that the render thread must destroy: the name it had, the address the loader holds for it and its kind
/// (a block mesh handle is the loader's box of its parts).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MeshFree {
    pub key: MeshKey,
    pub handle: usize,
    pub kind: MeshKind,
}
