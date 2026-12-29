use std::collections::VecDeque;

/// The chunk columns still to be built again, nearest first, given out a batch for each frame. It holds at most the
/// columns of two squares of `MAX_RADIUS` (one around each centre of a start); a new start replaces them.
pub struct RebuildQueue {
    // chunk x and z, nearest first
    columns: VecDeque<[i32; 2]>,
}

impl Default for RebuildQueue {
    fn default() -> Self {
        Self::new()
    }
}

impl RebuildQueue {
    /// The columns one frame takes.
    pub const BATCH: usize = 64;
    /// The largest radius, in chunks.
    pub const MAX_RADIUS: u32 = 96;
    // The lowest and highest block of a column.
    const BOTTOM: i32 = -64;
    const TOP: i32 = 319;

    pub fn new() -> Self {
        Self { columns: VecDeque::new() }
    }

    /// Queues the columns `radius` chunks around the chunk `center` (chunk x and z) and, with `second`, those around
    /// it too, each column once, the nearest to `center` first.
    pub fn start(&mut self, center: [i32; 2], second: Option<[i32; 2]>, radius: u32) {
        let radius = radius.min(Self::MAX_RADIUS);
        self.columns.clear();
        self.columns.extend(Self::square(center, radius));
        if let Some(second) = second.filter(|second| *second != center) {
            let held = |column: &[i32; 2]| (0..2).all(|axis| column[axis].abs_diff(center[axis]) <= radius);
            self.columns.extend(Self::square(second, radius).filter(|column| !held(column)));
        }
        // The sort is stable, so columns at one distance keep the order of their square.
        self.columns.make_contiguous().sort_by_key(|column| {
            (0..2).map(|axis| u64::from(column[axis].abs_diff(center[axis])).pow(2)).fold(0, u64::saturating_add)
        });
    }

    /// Goes from the square `radius` chunks around `from` to the one around `to`: queues the columns that only the new
    /// square has, and drops the queued ones it does not have. A queue that is only followed holds one square at most.
    pub fn follow(&mut self, from: [i32; 2], to: [i32; 2], radius: u32) {
        let radius = radius.min(Self::MAX_RADIUS);
        let held =
            |center: [i32; 2], column: &[i32; 2]| (0..2).all(|axis| column[axis].abs_diff(center[axis]) <= radius);
        self.columns.retain(|column| held(to, column));
        self.columns.extend(Self::square(to, radius).filter(|column| !held(from, column)));
    }

    // The columns of the square `radius` chunks around `center`.
    fn square(center: [i32; 2], radius: u32) -> impl Iterator<Item = [i32; 2]> {
        let radius = radius as i32;
        (-radius..=radius).flat_map(move |x| {
            (-radius..=radius).map(move |z| [center[0].saturating_add(x), center[1].saturating_add(z)])
        })
    }

    /// The block boxes (lowest and highest block) of the next batch of columns.
    pub fn take(&mut self) -> Vec<([i32; 3], [i32; 3])> {
        let count = self.columns.len().min(Self::BATCH);
        self.columns
            .drain(..count)
            .map(|column| {
                let [x, z] = column.map(|axis| axis.saturating_mul(16));
                ([x, Self::BOTTOM, z], [x.saturating_add(15), Self::TOP, z.saturating_add(15)])
            })
            .collect()
    }

    pub fn clear(&mut self) {
        self.columns.clear();
    }

    pub fn is_empty(&self) -> bool {
        self.columns.is_empty()
    }
}
