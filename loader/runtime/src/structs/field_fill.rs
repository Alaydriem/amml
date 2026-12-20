/// How one per-vertex field of an open mesh takes the vertices appended from another mesh (`MeshPost::field_fill`):
/// copied from the source, filled with a neutral value, or left as it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldFill {
    Gather,
    Neutral,
    Skip,
}
