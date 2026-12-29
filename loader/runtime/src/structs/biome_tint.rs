use crate::TintLines;

/// The tint of one biome.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BiomeTint {
    pub biome: String,
    // red, green, blue
    pub color: [u8; 3],
    // red, green, blue
    pub line_color: [u8; 3],
    pub lines: TintLines,
}
