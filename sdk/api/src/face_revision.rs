use std::num::NonZeroU64;

/// Names one state of the pixels of a face.
///
/// The provider gives a new revision for each change of the pixels and never uses a revision again
/// for other pixels, also after the provider was turned off and on. A consumer that holds a
/// revision then sees every skin change. A revision is valid only for the provider that gave it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FaceRevision(pub NonZeroU64);
