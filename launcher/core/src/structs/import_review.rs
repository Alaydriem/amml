use crate::{DataTarget, FileReview, ReviewItem};

// What an import of some files into one target would write, before anything is written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportReview {
    pub target: DataTarget,
    pub files: Vec<FileReview>,
}

impl ImportReview {
    // (packs, worlds) that will be written
    pub fn writes(&self) -> (u32, u32) {
        let mut packs = 0;
        let mut worlds = 0;
        for file in self.files.iter().filter(|file| file.refused.is_none()) {
            for item in &file.items {
                match item {
                    ReviewItem::Pack { status, .. } if status.writes() => packs += 1,
                    ReviewItem::World { .. } => worlds += 1,
                    ReviewItem::Pack { .. } => {}
                }
            }
        }
        (packs, worlds)
    }

    pub fn bytes(&self) -> u64 {
        self.files.iter().map(FileReview::bytes).sum()
    }
}
