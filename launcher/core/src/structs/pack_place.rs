// Where a pack lives in a data folder: the global packs, the development packs, or inside one world (its name).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PackPlace {
    Global,
    Development,
    World(String),
}
