/// The season path of leaves: the game draws snowy leaves in a season render layer, and writes a lookup into the
/// season texture in place of the vertex colour. A tint and a line colour do not show on that path.
pub struct TintSeason;

impl TintSeason {
    /// The layer that leaves of `layer` have without snow; any layer but the two season layers is itself.
    pub fn without_snow(layer: u8) -> u8 {
        match layer {
            9 => 5,
            10 => 7,
            other => other,
        }
    }

    /// Whether the RGBA8 vertex colour `color` (red in the low byte) is a season lookup: blue is full, and red is the
    /// middle of one of the first six of eight columns.
    pub fn is_season_color(color: u32) -> bool {
        let [red, _, blue, _] = color.to_le_bytes();
        blue == u8::MAX && (0..6).any(|column| (u32::from(red) * 16).abs_diff((2 * column + 1) * 255) < 16)
    }
}
