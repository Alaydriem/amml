/// The frames of this session whose list was not submitted, and whether one still waits for its surface to end.
#[derive(Debug, Default)]
pub struct DropCount {
    count: u32,
    pending: bool,
}

impl DropCount {
    /// The dropped frames after which the overlay is off for the session.
    pub const LIMIT: u32 = 3;

    pub const fn new() -> Self {
        Self { count: 0, pending: false }
    }

    /// A frame was dropped: its surface has to end.
    pub fn note(&mut self) {
        self.count = self.count.saturating_add(1);
        self.pending = true;
    }

    /// A frame was dropped on purpose: its surface has to end, and it does not count toward `LIMIT`.
    pub fn note_uncounted(&mut self) {
        self.pending = true;
    }

    /// True while the surface of a dropped frame has not ended.
    pub fn is_pending(&self) -> bool {
        self.pending
    }

    /// The surface ended, for this or any other reason.
    pub fn surface_ended(&mut self) {
        self.pending = false;
    }

    /// True while the surface that has to end is that of the drop that spends `LIMIT`.
    pub fn is_last(&self) -> bool {
        self.count >= Self::LIMIT && self.pending
    }

    /// True once `LIMIT` frames were dropped and the surface of the last one has ended.
    pub fn is_spent(&self) -> bool {
        self.count >= Self::LIMIT && !self.pending
    }
}
