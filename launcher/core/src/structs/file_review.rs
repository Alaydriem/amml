use crate::ReviewItem;
use std::path::PathBuf;

// What one import file holds. A refused file has a plain reason and no items, and the others still import.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileReview {
    pub file: PathBuf,
    pub items: Vec<ReviewItem>,
    pub refused: Option<String>,
}

impl FileReview {
    pub fn refuse(file: PathBuf, reason: String) -> FileReview {
        FileReview { file, items: Vec::new(), refused: Some(reason) }
    }

    // the declared unpacked bytes of the items that will be written
    pub fn bytes(&self) -> u64 {
        if self.refused.is_some() {
            return 0;
        }
        self.items
            .iter()
            .map(|item| match item {
                crate::ReviewItem::Pack { status, bytes, .. } if status.writes() => *bytes,
                crate::ReviewItem::World { bytes, .. } => *bytes,
                crate::ReviewItem::Pack { .. } => 0,
            })
            .sum()
    }
}
