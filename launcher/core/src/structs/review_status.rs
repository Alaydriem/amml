// What the import would do with one pack.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReviewStatus {
    New,
    // the same UUID is installed at a lower version; `worlds` are the names of the worlds that list that version
    Replaces { old: [u32; 3], worlds: Vec<String> },
    // the same UUID at the same or a higher version; skipped
    AlreadyThere,
    // the same UUID is in a development packs folder or in a linked folder; skipped, so work in progress is never
    // written over and nothing is removed through a link
    AlreadyThereDevelopment,
    // a pack inside a world file: it goes in with the world
    StaysInWorld,
}

impl ReviewStatus {
    pub fn writes(&self) -> bool {
        matches!(self, Self::New | Self::Replaces { .. })
    }
}
