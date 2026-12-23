/// The mods already told, since the last bind, that their `FramePresent` listener shows nothing in a D3D12 game.
#[derive(Debug, Default)]
pub struct OldListenerNote {
    owners: Vec<usize>,
}

impl OldListenerNote {
    /// The most mods noted for one bind.
    pub const LIMIT: usize = 64;

    pub const fn new() -> Self {
        Self { owners: Vec::new() }
    }

    /// True the first time for the mod at `owner`, while there is room for it.
    pub fn note(&mut self, owner: usize) -> bool {
        if self.owners.len() >= Self::LIMIT || self.owners.contains(&owner) {
            return false;
        }
        self.owners.push(owner);
        true
    }

    /// Forgets every mod, for a new bind.
    pub fn clear(&mut self) {
        self.owners.clear();
    }
}
