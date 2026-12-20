use crate::ImportTab;

// What an import wrote. `last` is the tab of the last item written; `None` when nothing was written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportOutcome {
    pub packs: u32,
    pub worlds: u32,
    pub last: Option<ImportTab>,
}
