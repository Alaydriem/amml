use crate::TintLines;

/// The tint of one biome, as `BiomeTints::set` takes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BiomeTintSpec<'a> {
    /// The full name of the biome, for example `minecraft:lush_caves`; at most 128 bytes.
    pub biome: &'a str,
    /// What the colour of each block of the biome is multiplied by: red, green, blue.
    pub color: [u8; 3],
    pub lines: TintLines,
}
