/// What a cell of a mesher grid is against the world block at its position, from `BlockMesher::build_with_states`.
/// Only the inner cells that hold a block other than air get a state, and only with `MesherOptions::skip_matching_world`;
/// every other cell is `None`.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum CellState {
    /// No comparison was made: a border cell, an empty cell, an air cell, or `skip_matching_world` is off.
    #[default]
    None = 0,
    /// The world block is the same block, state included; the cell is also in `MeshBuilt::skipped`.
    Match = 1,
    /// The world block is air: the cell still needs its block.
    Empty = 2,
    /// The world block is another block, or the same block type in another state.
    Wrong = 3,
}

impl CellState {
    /// The state a loader byte stands for; a byte the loader does not define gives `None`.
    pub fn from_byte(byte: u8) -> Self {
        match byte {
            1 => Self::Match,
            2 => Self::Empty,
            3 => Self::Wrong,
            _ => Self::None,
        }
    }
}
