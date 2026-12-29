/// The line strips a chunk build has drawn, by the block edge each one lies on, so that the strip of the next block goes
/// on from it: what is held is the mesh vertex the strip starts at. The answers belong to one build.
///
/// `SLOTS` strips are held, each in the one slot of its key; a strip whose slot another one takes is only not joined
/// again.
#[derive(Debug, Clone, Default)]
pub struct TintStripBook {
    // The key and the first vertex; key 0 is an empty slot. Empty until the first strip is noted.
    slots: Vec<(u32, u32)>,
}

impl TintStripBook {
    /// The most strips held.
    pub const SLOTS: usize = 1 << 11;

    pub fn new() -> Self {
        Self::default()
    }

    /// The key of the edge towards `step` of the side `normal` of the block at `pos`; both are one step along one axis.
    /// Blocks at the same place in two chunk sections have the same key.
    pub fn key(pos: [i32; 3], normal: [i32; 3], step: [i32; 3]) -> u32 {
        let block = pos.iter().fold(0, |held, axis| held << 4 | (axis & 15) as u32);
        // Bit 18 keeps a key apart from an empty slot.
        1 << 18 | block << 6 | Self::direction(normal) << 3 | Self::direction(step)
    }

    /// The first vertex of the strip noted for `key`.
    pub fn get(&self, key: u32) -> Option<usize> {
        self.slots.get(Self::slot(key)).filter(|(held, _)| *held == key).map(|(_, vertex)| *vertex as usize)
    }

    /// The strip on the edge of `key` starts at `vertex`. The first one makes the room for all.
    pub fn note(&mut self, key: u32, vertex: usize) {
        let Ok(vertex) = u32::try_from(vertex) else { return };
        if self.slots.is_empty() {
            self.slots.resize(Self::SLOTS, (0, 0));
        }
        self.slots[Self::slot(key)] = (key, vertex);
    }

    // 0 to 5 for the six directions.
    fn direction(step: [i32; 3]) -> u32 {
        let axis = (0..3).find(|axis| step[*axis] != 0).unwrap_or(0);
        axis as u32 * 2 + u32::from(step[axis] > 0)
    }

    fn slot(key: u32) -> usize {
        // Fibonacci hashing: the high bits of the product differ for keys that are close together.
        (key.wrapping_mul(0x9E37_79B9) >> (u32::BITS - Self::SLOTS.trailing_zeros())) as usize
    }
}
