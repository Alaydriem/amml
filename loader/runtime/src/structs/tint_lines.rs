/// Where the lines of a biome tint are drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TintLines {
    /// Around the flat areas of the biome: where the biome or the surface ends.
    Flat,
    /// Along the block edges at multiples of four blocks.
    Grid,
}
