// What an export writes: a world as `.mcworld` or a pack as `.mcpack`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportItem {
    World,
    Pack,
}

impl ExportItem {
    pub fn extension(self) -> &'static str {
        match self {
            Self::World => "mcworld",
            Self::Pack => "mcpack",
        }
    }

    // the file name stem when the name has no letter Windows accepts
    pub fn fallback(self) -> &'static str {
        match self {
            Self::World => "world",
            Self::Pack => "pack",
        }
    }
}
