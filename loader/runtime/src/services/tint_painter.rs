use crate::BlockFace;

/// The colours and lines of a biome tint on the faces of one block.
pub struct TintPainter;

impl TintPainter {
    /// The blocks between two lines of a grid.
    pub const GRID: i32 = 4;
    /// The width of a line, in blocks.
    pub const LINE_WIDTH: f32 = 0.02;
    /// How far a line lies out from its face, in blocks.
    pub const LINE_LIFT: f32 = 0.004;
    /// `TintMethod::Water`.
    pub const WATER: u8 = 6;
    // `TintMethod::Size`: the game's policy table holds the methods below it.
    const METHODS: u8 = 9;

    /// Multiplies the red, green and blue of a packed vertex colour (red lowest, alpha highest) by `tint` (red, green,
    /// blue) and keeps the alpha.
    pub fn multiply(color: u32, tint: [u8; 3]) -> u32 {
        let mut bytes = color.to_le_bytes();
        for (channel, factor) in bytes.iter_mut().zip(tint) {
            // The rounded product of two bytes over 255 is at most 255.
            *channel = ((u16::from(*channel) * u16::from(factor) + 127) / 255) as u8;
        }
        u32::from_le_bytes(bytes)
    }

    /// The colour `tint` at the brightness of a packed vertex colour (red lowest, alpha highest): each channel of `tint`
    /// scaled by the largest of red, green and blue, so that the shading stays and the hue goes. Keeps the alpha.
    pub fn recolor(color: u32, tint: [u8; 3]) -> u32 {
        let [red, green, blue, alpha] = color.to_le_bytes();
        let brightness = red.max(green).max(blue);
        Self::multiply(u32::from_le_bytes([brightness, brightness, brightness, alpha]), tint)
    }

    /// Whether a block of the tint method `method` (`BlockType.mTintMethod`) has its colour in its vertices: every
    /// method of the game's table but none and water.
    pub fn colors_itself(method: u8) -> bool {
        (1..Self::METHODS).contains(&method) && method != Self::WATER
    }

    /// Whether the edge `side` of `face` lies on a line of the grid.
    pub fn grid_line(face: &BlockFace, side: usize) -> bool {
        face.boundary(side).rem_euclid(Self::GRID) == 0
    }

    /// Whether an edge gets a line around a flat area: it is left out only when the block across it is in the same
    /// biome, is a whole block (a full cube, and for a leaf face leaves too) and has no whole block over it.
    pub fn flat_line(same_biome: bool, next_is_whole: bool, over_is_whole: bool) -> bool {
        !same_biome || !next_is_whole || over_is_whole
    }

    /// The line along the edge `side` of `face`: a strip inside the face, lifted off it, that faces the way the face
    /// does. Its corners are the two ends of the edge, then the two inner corners.
    pub fn strip(face: &BlockFace, side: usize) -> [[f32; 3]; 4] {
        let corners = face.corners();
        let normal = face.normal();
        let at = |index: usize| corners[(side + index) % 4];
        // The point a line width from the corner `from` towards the corner `to`.
        let inner = |from: [f32; 3], to: [f32; 3]| -> [f32; 3] {
            std::array::from_fn(|axis| from[axis] + Self::LINE_WIDTH * (to[axis] - from[axis]))
        };
        [at(0), at(1), inner(at(1), at(2)), inner(at(0), at(3))]
            .map(|corner| std::array::from_fn(|axis| corner[axis] + Self::LINE_LIFT * normal[axis] as f32))
    }
}
