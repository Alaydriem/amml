use std::num::NonZeroU64;

use crate::FaceRevision;

/// The answer to one face read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FaceRead {
    /// The pixels were written to the buffer; this is their revision.
    Copied(FaceRevision),
    /// The face still has the revision the caller gave. The buffer was not written.
    Unchanged,
    /// The provider has no face for this actor.
    NoFace,
    /// The provider cannot answer: it is turned off, or the call failed.
    Off,
}

impl FaceRead {
    const COPIED: u32 = 0;
    const UNCHANGED: u32 = 1;
    const NO_FACE: u32 = 2;
    pub(crate) const OFF: u32 = 3;

    /// The status code of the table's read function.
    pub(crate) fn status(self) -> u32 {
        match self {
            Self::Copied(_) => Self::COPIED,
            Self::Unchanged => Self::UNCHANGED,
            Self::NoFace => Self::NO_FACE,
            Self::Off => Self::OFF,
        }
    }

    /// An unknown status, a copy without a revision, and `Unchanged` for a caller that gave no
    /// revision read as `Off`.
    pub(crate) fn from_status(status: u32, revision: u64, gave_revision: bool) -> Self {
        match status {
            Self::COPIED => {
                NonZeroU64::new(revision).map_or(Self::Off, |revision| Self::Copied(FaceRevision(revision)))
            }
            Self::UNCHANGED if gave_revision => Self::Unchanged,
            Self::NO_FACE => Self::NoFace,
            _ => Self::Off,
        }
    }
}
