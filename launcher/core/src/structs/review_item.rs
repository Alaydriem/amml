use crate::{ItemSource, PackManifest, ReviewStatus};

// One thing found in an import file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReviewItem {
    Pack { manifest: PackManifest, status: ReviewStatus, source: ItemSource, bytes: u64 },
    World { name: String, bytes: u64, mode: Option<String>, name_taken: bool, source: ItemSource },
}
