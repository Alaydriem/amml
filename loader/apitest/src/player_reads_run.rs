use std::time::Instant;

use amml_api::{ActorUniqueId, ApiError, LocalPlayer, LocatorEntry};

/// What `PlayerReads` has done so far in one run.
pub struct PlayerReadsRun {
    pub samples: u32,
    pub last: Option<Instant>,
    // True once one sample had every read of an available area
    pub passed: bool,
    // The own id of the last sample that had one
    pub own: Option<ActorUniqueId>,
    // True once the locator bar read said its area is not available
    pub locator_missing: bool,
    // Holds at most `LocalPlayer::LOCATOR_MAX`; each read replaces its content
    pub entries: Vec<LocatorEntry>,
}

impl Default for PlayerReadsRun {
    fn default() -> Self {
        Self::new()
    }
}

impl PlayerReadsRun {
    pub const fn new() -> Self {
        Self { samples: 0, last: None, passed: false, own: None, locator_missing: false, entries: Vec::new() }
    }

    /// Judges the reads of one sample. A read of an area that is not available is waived; a failed read
    /// of an available area does not pass. True the first time the locator bar area is not available.
    pub fn judge(
        &mut self,
        unique_id_offered: bool,
        own: Option<ActorUniqueId>,
        locator: &Result<(), ApiError>,
    ) -> bool {
        let missing = matches!(locator, Err(ApiError::NotAvailable));
        let newly = missing && !self.locator_missing;
        self.locator_missing |= missing;
        self.own = own.or(self.own);
        self.passed |= (missing || locator.is_ok()) && (own.is_some() || !unique_id_offered);
        newly
    }

    /// Empties `entries` and makes it ready for a read without a reallocation.
    pub fn reserve(&mut self) {
        self.entries.clear();
        self.entries.reserve(LocalPlayer::LOCATOR_MAX);
    }
}
