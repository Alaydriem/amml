// What a pack changes in the game: its look (resources) or its behaviour (data and scripts).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PackKind {
    Resource,
    Behavior,
}
