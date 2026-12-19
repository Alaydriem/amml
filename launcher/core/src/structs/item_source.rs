use std::path::PathBuf;

// Where one import item sits in its file: an optional nested archive (a `.mcpack` inside an `.mcaddon`), then the
// folder prefix inside that archive. An empty prefix is the archive root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemSource {
    pub nested: Option<PathBuf>,
    pub prefix: PathBuf,
}
