/// A whole side of a block, as a quad the block tessellator wrote: its corners are relative to the chunk section of the
/// block, its position is in world coordinates. An edge `side` (0 to 3) runs from corner `side` to the next corner.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BlockFace {
    corners: [[f32; 3]; 4],
    pos: [i32; 3],
    // the outward direction, one step along one axis
    normal: [i32; 3],
}

impl BlockFace {
    // How far a corner may lie from the corner of the block.
    const TOLERANCE: f32 = 1e-3;

    /// The face `quad` is of the block at `pos`; `None` when the quad is not a whole side of that block.
    pub fn of(quad: &[[f32; 3]; 4], pos: [i32; 3]) -> Option<Self> {
        let base = pos.map(|axis| (axis & 15) as f32);
        // One bit for each axis: set for a corner on the high side of the block.
        let mut bits = [0u8; 4];
        for (corner, held) in quad.iter().zip(&mut bits) {
            for axis in 0..3 {
                let from = corner[axis] - base[axis];
                if (from - 1.0).abs() <= Self::TOLERANCE {
                    *held |= 1 << axis;
                } else if from.abs() > Self::TOLERANCE {
                    return None;
                }
            }
        }
        // A whole side goes round a square: each edge changes one axis and opposite corners differ in two.
        let edges = (0..4).all(|side| (bits[side] ^ bits[(side + 1) % 4]).count_ones() == 1);
        let diagonals = (0..2).all(|at| (bits[at] ^ bits[at + 2]).count_ones() == 2);
        if !edges || !diagonals {
            return None;
        }
        let in_plane = (bits[0] ^ bits[2]) | (bits[1] ^ bits[3]);
        let axis = (0..3).find(|axis| in_plane & (1 << axis) == 0)?;
        let mut normal = [0; 3];
        normal[axis] = if bits[0] & (1 << axis) == 0 { -1 } else { 1 };
        Some(Self { corners: *quad, pos, normal })
    }

    /// The block this face looks into.
    pub fn front(&self) -> [i32; 3] {
        std::array::from_fn(|axis| self.pos[axis] + self.normal[axis])
    }

    /// The block next to this one across the edge `side`, in the plane of the face.
    pub fn neighbour(&self, side: usize) -> [i32; 3] {
        let step = self.step(side);
        std::array::from_fn(|axis| self.pos[axis] + step[axis])
    }

    /// The block that lies on the neighbour across the edge `side`, in the direction the face looks.
    pub fn over(&self, side: usize) -> [i32; 3] {
        let next = self.neighbour(side);
        std::array::from_fn(|axis| next[axis] + self.normal[axis])
    }

    /// The position of the block the face is of.
    pub fn pos(&self) -> [i32; 3] {
        self.pos
    }

    /// The direction the edge `side` runs, from its corner to the next one, one step along one axis.
    pub fn along(&self, side: usize) -> [i32; 3] {
        let (from, to) = (self.corners[side % 4], self.corners[(side + 1) % 4]);
        std::array::from_fn(|axis| (to[axis] - from[axis]).round() as i32)
    }

    /// The world coordinate, on the axis it crosses, of the block boundary the edge `side` lies on.
    pub(crate) fn boundary(&self, side: usize) -> i32 {
        let step = self.step(side);
        let axis = (0..3).find(|axis| step[*axis] != 0).unwrap_or(0);
        self.pos[axis] + i32::from(step[axis] > 0)
    }

    pub(crate) fn corners(&self) -> &[[f32; 3]; 4] {
        &self.corners
    }

    /// The outward direction, one step along one axis.
    pub fn normal(&self) -> [i32; 3] {
        self.normal
    }

    /// The direction from the middle of the face to the middle of the edge `side`, one step along one axis.
    pub fn step(&self, side: usize) -> [i32; 3] {
        let (from, to) = (self.corners[side % 4], self.corners[(side + 1) % 4]);
        std::array::from_fn(|axis| {
            let middle = self.corners.iter().map(|corner| corner[axis]).sum::<f32>() / 4.0;
            (((from[axis] + to[axis]) / 2.0 - middle) * 2.0).round() as i32
        })
    }
}
