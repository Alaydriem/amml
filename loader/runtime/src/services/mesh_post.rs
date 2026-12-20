use crate::FieldFill;

/// The steps the block mesher applies to the vertices the game's block tessellator wrote for one block, before the mesh
/// is ended: each quad pushed 0.01 into its own cell along its normal (so a real face over a ghost face always wins), the
/// alpha in every vertex colour, a back face for the one-quad shapes, the positions moved to the grid origin and the box
/// fitted to them. Quads are four vertices in a row, as the tessellator writes a quad list.
pub struct MeshPost;

impl MeshPost {
    /// How far each quad moves into its own cell.
    pub const PUSH: f32 = 0.01;
    /// The vertices of one quad.
    pub const QUAD: usize = 4;
    /// The render layers the chunk builder walks in the extra layer bits: 0 to 15h on both gate builds (`cmp esi,15h;
    /// jbe` with `bt edx,esi`).
    pub const LAYER_COUNT: u32 = 22;
    /// The opaque render layer: stone, planks and every full block (read in game on 1.26.71).
    pub const OPAQUE_LAYER: i32 = 5;
    /// The `BlockShape` values drawn from both sides: the shapes the exe names `cross_texture` (1), `rows` (6), `vine`
    /// (20), `seagrass` (97) and `chain` (123), and the three shapes whose case draws with the cross pair writer of the
    /// chain (121, 122, 129); the same values on both gate builds.
    pub const TWO_SIDED_SHAPES: [i32; 8] = [1, 6, 20, 97, 121, 122, 123, 129];
    /// `mce::PrimitiveMode::QuadList`.
    pub const QUAD_LIST: u8 = 1;
    /// `mce::PrimitiveMode::TriangleList`.
    pub const TRIANGLE_LIST: u8 = 2;
    // The step from a quad's centre along its normal that lands in one of the two cells beside it.
    const OWNER_STEP: f32 = 1e-3;
    // A normal shorter than this has no direction.
    const MIN_NORMAL: f32 = 1e-8;
    // A face whose centre lies closer than this to the cell centre along its normal has no inside.
    const MIN_DEPTH: f32 = 1e-4;
    // A quad faces up when its outward normal is within 60 degrees of +y.
    const UP_COS: f32 = 0.5;

    /// Moves each whole quad of `positions` `PUSH` along its normal towards `centre`, the centre of the block's cell. A
    /// quad with no normal, one whose plane passes through the centre, and vertices that are not whole quads keep their
    /// place.
    pub fn push_in(positions: &mut [[f32; 3]], centre: [f32; 3]) {
        if !positions.len().is_multiple_of(Self::QUAD) {
            return;
        }
        for quad in positions.as_chunks_mut::<{ Self::QUAD }>().0 {
            let normal = Self::cross(quad);
            let length = Self::length(normal);
            if length < Self::MIN_NORMAL {
                continue;
            }
            let face: [f32; 3] =
                std::array::from_fn(|axis| quad.iter().map(|vertex| vertex[axis]).sum::<f32>() / 4.0 - centre[axis]);
            let depth: f32 = (0..3).map(|axis| normal[axis] * face[axis]).sum::<f32>() / length;
            if depth.abs() < Self::MIN_DEPTH {
                continue;
            }
            let step = -depth.signum() * Self::PUSH / length;
            for vertex in quad.iter_mut() {
                for axis in 0..3 {
                    vertex[axis] += normal[axis] * step;
                }
            }
        }
    }

    /// Writes `alpha` into the high byte of every packed colour (ABGR, alpha highest).
    pub fn set_alpha(colors: &mut [u32], alpha: u8) {
        let value = u32::from(alpha) << 24;
        for color in colors {
            *color = (*color & 0x00FF_FFFF) | value;
        }
    }

    /// Whether a block of `shape` (`BlockGraphics::mBlockShape`) gets a back face.
    pub fn is_two_sided(shape: i32) -> bool {
        Self::TWO_SIDED_SHAPES.contains(&shape)
    }

    /// The back face copy of the per-vertex values `values`: each quad again with its vertices in reverse order, each
    /// value through `map`. `None` when the values are not whole quads.
    pub fn reversed<T: Copy>(values: &[T], map: impl Fn(T) -> T) -> Option<Vec<T>> {
        if !values.len().is_multiple_of(Self::QUAD) {
            return None;
        }
        Some(
            values
                .as_chunks::<{ Self::QUAD }>()
                .0
                .iter()
                .flat_map(|quad| quad.iter().rev().map(|value| map(*value)))
                .collect(),
        )
    }

    /// How a field of an open mesh with `base` vertices, holding `held` values, takes the vertices of a source mesh of
    /// `vertices` vertices whose field holds `source` values: an empty mesh takes a field the source has for every vertex
    /// and leaves out the others; a mesh that holds the field for every vertex takes the source's values, or a neutral
    /// value when the source has none for every vertex; a field the mesh does not hold (or holds part way) stays as it
    /// is, so every field stays whole.
    pub fn field_fill(held: usize, base: usize, source: usize, vertices: usize) -> FieldFill {
        let whole_source = source > 0 && source == vertices;
        match (base, held) {
            (0, 0) if whole_source => FieldFill::Gather,
            (0, _) => FieldFill::Skip,
            (base, held) if held == base && whole_source => FieldFill::Gather,
            (base, held) if held == base => FieldFill::Neutral,
            _ => FieldFill::Skip,
        }
    }

    /// A normal or tangent of the back face: x, y and z negated, w kept.
    pub fn turn_normal(vector: [f32; 4]) -> [f32; 4] {
        [-vector[0], -vector[1], -vector[2], vector[3]]
    }

    /// Moves `positions` from world coordinates to coordinates relative to the block position `origin`.
    pub fn shift(positions: &mut [[f32; 3]], origin: [i32; 3]) {
        let origin = origin.map(|axis| axis as f32);
        for position in positions {
            for axis in 0..3 {
                position[axis] -= origin[axis];
            }
        }
    }

    /// The box of `positions`, lowest corner first; zero for none.
    pub fn fit_aabb(positions: &[[f32; 3]]) -> [[f32; 3]; 2] {
        let Some(first) = positions.first() else {
            return [[0.0; 3]; 2];
        };
        let (mut low, mut high) = (*first, *first);
        for vertex in positions {
            for axis in 0..3 {
                low[axis] = low[axis].min(vertex[axis]);
                high[axis] = high[axis].max(vertex[axis]);
            }
        }
        [low, high]
    }

    /// The render layers a block is tessellated in, as the chunk builder queues it: its main layer `main`
    /// (`Block::getRenderLayer`), then each bit of `extra` (`BlockType::getExtraRenderLayers`) below `LAYER_COUNT` that
    /// is not the main layer, rising.
    pub fn passes(main: u8, extra: u32) -> impl Iterator<Item = i32> {
        let real = (1u32 << Self::LAYER_COUNT) - 1;
        let own = 1u32.checked_shl(u32::from(main)).unwrap_or(0);
        let bits = extra & real & !own;
        std::iter::once(i32::from(main)).chain((0..Self::LAYER_COUNT as i32).filter(move |bit| bits & (1 << bit) != 0))
    }

    /// The rank of a render layer in the order a mesh holds its passes, lowest first: the opaque layer (5 on 1.26.71),
    /// then the cut-out layers above it rising (alpha test 8, leaves 10, double-sided alpha test 11 and the others),
    /// then the layers below it rising (blend 3, water). In one mesh the depth of a cut-out quad covers what is drawn
    /// after it, so a cut-out block drawn before the opaque block behind it shows what lies past both through its
    /// holes; the blend layers come last as the game draws them.
    pub fn pass_rank(layer: i32) -> i32 {
        match layer {
            Self::OPAQUE_LAYER => 0,
            layer if layer > Self::OPAQUE_LAYER => layer,
            layer => Self::LAYER_COUNT as i32 + layer,
        }
    }

    /// Whether `layer` is one of the layers the game draws after the opaque and cut-out layers (the layers below the opaque
    /// layer: blend, water): their texels may be part transparent, so they draw with a blend material, never with alpha
    /// test.
    pub fn is_blend_layer(layer: i32) -> bool {
        Self::pass_rank(layer) >= Self::LAYER_COUNT as i32
    }

    /// The cross product of the first two edges of `quad`.
    pub fn cross(quad: &[[f32; 3]]) -> [f32; 3] {
        let a: [f32; 3] = std::array::from_fn(|axis| quad[1][axis] - quad[0][axis]);
        let b: [f32; 3] = std::array::from_fn(|axis| quad[2][axis] - quad[0][axis]);
        [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
    }

    /// Multiplies the red, green and blue of the packed colours (ABGR, red lowest) of one block by `colour`, each channel
    /// clamped to 0 to 1, and keeps the alpha. The game's tessellator leaves a block whose tint method asks for a biome
    /// colour grey on this path, so a block with a colour already (a vertex whose channels differ) was tinted by the game
    /// and is left as it is. With `top_only` only the quads whose outward normal points up (within 60 degrees of +y, seen
    /// from `centre`, the block's cell centre) take the colour. Gives whether a colour changed: false for colours that do
    /// not cover `positions`, a colour of no red, green and blue (it would turn the block black), a block that has a
    /// colour, and `top_only` with vertices that are not whole quads.
    pub fn tint(
        positions: &[[f32; 3]],
        colors: &mut [u32],
        centre: [f32; 3],
        colour: [f32; 3],
        top_only: bool,
    ) -> bool {
        if positions.len() != colors.len() || colors.is_empty() {
            return false;
        }
        let multiply = colour.map(|channel| channel.clamp(0.0, 1.0));
        if multiply == [0.0; 3] || !colors.iter().all(|color| Self::is_grey(*color)) {
            return false;
        }
        if top_only && !positions.len().is_multiple_of(Self::QUAD) {
            return false;
        }
        for (quad, quad_colors) in colors.chunks_mut(Self::QUAD).enumerate() {
            if top_only {
                let corners = &positions[quad * Self::QUAD..(quad + 1) * Self::QUAD];
                if !Self::faces_up(corners, centre) {
                    continue;
                }
            }
            for color in quad_colors {
                let bytes = color.to_le_bytes();
                let mut out = bytes;
                for channel in 0..3 {
                    out[channel] = (f32::from(bytes[channel]) * multiply[channel]).round().min(255.0) as u8;
                }
                *color = u32::from_le_bytes(out);
            }
        }
        true
    }

    /// Sets the red, green and blue of every packed colour (ABGR, red lowest) to `colour`, each channel clamped to 0 to 1,
    /// and keeps the alpha. For a block the game coloured with values that are not a colour (the snow parameters the
    /// foliage policies give a snowy block). Gives whether a colour was written: false for no colours or a colour of no
    /// red, green and blue.
    pub fn recolour(colors: &mut [u32], colour: [f32; 3]) -> bool {
        let channels = colour.map(|channel| (channel.clamp(0.0, 1.0) * 255.0).round() as u8);
        if colors.is_empty() || channels == [0; 3] {
            return false;
        }
        for color in colors {
            let [_, _, _, alpha] = color.to_le_bytes();
            *color = u32::from_le_bytes([channels[0], channels[1], channels[2], alpha]);
        }
        true
    }

    /// The vertex index of each corner of each quad of a mesh of `vertices` vertices in primitive `mode` with `indices`,
    /// four a quad, for a copy as a quad list. Without indices, a quad list or a triangle list of whole quads gives the
    /// vertices in order. With indices, a quad list (`QUAD_LIST`) takes four at a time; a triangle list
    /// (`TRIANGLE_LIST`) takes a pair of triangles `a b c a c d` (or `a b c c d a`) as the quad `a b c d` and any other
    /// triangle `a b c` as `a b c c`, whose second triangle has no area. `None` for any other mode, an index past the
    /// vertices, or a count that is not whole primitives.
    pub fn quad_corners(mode: u8, indices: &[u32], vertices: usize) -> Option<Vec<u32>> {
        if indices.is_empty() {
            let known = mode == Self::QUAD_LIST || mode == Self::TRIANGLE_LIST;
            return (known && vertices.is_multiple_of(Self::QUAD))
                .then(|| (0..u32::try_from(vertices).unwrap_or(u32::MAX)).collect());
        }
        if indices.iter().any(|index| usize::try_from(*index).map_or(true, |index| index >= vertices)) {
            return None;
        }
        match mode {
            Self::QUAD_LIST if indices.len().is_multiple_of(Self::QUAD) => Some(indices.to_vec()),
            Self::TRIANGLE_LIST if indices.len().is_multiple_of(3) => {
                let triangles = indices.as_chunks::<3>().0;
                let mut corners = Vec::with_capacity(triangles.len() * Self::QUAD);
                let mut at = 0;
                while at < triangles.len() {
                    let [a, b, c] = triangles[at];
                    let paired = triangles.get(at + 1).and_then(|next| match *next {
                        [d, e, f] if d == a && e == c => Some(f),
                        [d, e, f] if d == c && f == a => Some(e),
                        _ => None,
                    });
                    match paired {
                        Some(d) => {
                            corners.extend([a, b, c, d]);
                            at += 2;
                        }
                        None => {
                            corners.extend([a, b, c, c]);
                            at += 1;
                        }
                    }
                }
                Some(corners)
            }
            _ => None,
        }
    }

    /// Moves each whole quad of `positions` (world coordinates) `PUSH` towards the centre of the cell that owns it: of
    /// the two cells a small step either side of the quad's centre along its normal, the first for which `owns` holds.
    /// A quad with no normal, or neither cell owned, keeps its place.
    pub fn push_in_quads(positions: &mut [[f32; 3]], owns: impl Fn([i32; 3]) -> bool) {
        if !positions.len().is_multiple_of(Self::QUAD) {
            return;
        }
        for quad in positions.as_chunks_mut::<{ Self::QUAD }>().0 {
            let normal = Self::cross(quad);
            let length = Self::length(normal);
            if length < Self::MIN_NORMAL {
                continue;
            }
            let centre: [f32; 3] =
                std::array::from_fn(|axis| quad.iter().map(|vertex| vertex[axis]).sum::<f32>() / 4.0);
            let cell_at = |sign: f32| -> [i32; 3] {
                std::array::from_fn(|axis| {
                    (centre[axis] + sign * Self::OWNER_STEP * normal[axis] / length).floor() as i32
                })
            };
            let Some(cell) = [cell_at(-1.0), cell_at(1.0)].into_iter().find(|cell| owns(*cell)) else { continue };
            let cell_centre = cell.map(|axis| axis as f32 + 0.5);
            Self::push_in(quad, cell_centre);
        }
    }

    // Whether the red, green and blue of a packed colour are equal.
    fn is_grey(color: u32) -> bool {
        let [red, green, blue, _] = color.to_le_bytes();
        red == green && red == blue
    }

    // Whether the outward normal of `quad` (away from `centre`) is within 60 degrees of +y. A quad with no normal, or
    // one whose plane passes through the centre, does not face up.
    fn faces_up(quad: &[[f32; 3]], centre: [f32; 3]) -> bool {
        let normal = Self::cross(quad);
        let length = Self::length(normal);
        if length < Self::MIN_NORMAL {
            return false;
        }
        let face: [f32; 3] =
            std::array::from_fn(|axis| quad.iter().map(|vertex| vertex[axis]).sum::<f32>() / 4.0 - centre[axis]);
        let depth: f32 = (0..3).map(|axis| normal[axis] * face[axis]).sum();
        if depth.abs() < Self::MIN_DEPTH * length {
            return false;
        }
        normal[1] * depth.signum() >= Self::UP_COS * length
    }

    fn length(vector: [f32; 3]) -> f32 {
        (vector[0] * vector[0] + vector[1] * vector[1] + vector[2] * vector[2]).sqrt()
    }
}
