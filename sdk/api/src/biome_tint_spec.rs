use crate::TintLines;

/// The tint of one biome, as `BiomeTints::set` takes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BiomeTintSpec<'a> {
    /// The full name of the biome, for example `minecraft:lush_caves`; at most 128 bytes.
    pub biome: &'a str,
    /// The colour of the blocks of the biome: red, green, blue. A block the game colours itself (leaves, grass, vines)
    /// takes this colour at its own brightness; every other block is multiplied by it.
    pub color: [u8; 3],
    /// The colour of the lines: red, green, blue.
    pub line_color: [u8; 3],
    pub lines: TintLines,
}
