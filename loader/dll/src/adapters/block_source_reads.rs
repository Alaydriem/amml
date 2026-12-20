use std::thread::ThreadId;

use amml_runtime::CacheWindow;

/// What one mesher build answers `BlockSource::getBlock` with while `BlockSourceOverride` has the build's block source
/// pointed at the loader's vtable copy: the cells of the build's padded grid, for that block source on the build's thread
/// only. A grid cell that is not empty gives its palette block, an empty cell the air block, as the tessellator's cache
/// window does; a position outside the grid has no answer here, so the world answers it.
pub struct BlockSourceReads<'a> {
    source: usize,
    thread: ThreadId,
    dims: [u32; 3],
    origin: [i32; 3],
    cells: &'a [u16],
    blocks: &'a [usize],
    air: usize,
}

impl<'a> BlockSourceReads<'a> {
    /// The reads of the grid `cells` of `dims` whose first cell is at the world position `origin` (palette `blocks`), for
    /// the block source `source` on the calling thread.
    pub fn new(source: usize, grid: ([u32; 3], [i32; 3], &'a [u16]), blocks: &'a [usize], air: usize) -> Self {
        let (dims, origin, cells) = grid;
        Self { source, thread: std::thread::current().id(), dims, origin, cells, blocks, air }
    }

    /// The block the build gives for a `getBlock` of the block source `source` at the world position `pos` on the calling
    /// thread; `None` for another block source, another thread or a position outside the grid.
    pub fn answer(&self, source: usize, pos: [i32; 3]) -> Option<usize> {
        if source != self.source || std::thread::current().id() != self.thread {
            return None;
        }
        self.block_at(pos)
    }

    /// The block of the grid at the world position `pos`; `None` outside the grid.
    pub fn block_at(&self, pos: [i32; 3]) -> Option<usize> {
        let offset = |axis: usize| -> Option<u32> {
            let offset = u32::try_from(pos[axis].checked_sub(self.origin[axis])?).ok()?;
            (offset < self.dims[axis]).then_some(offset)
        };
        let [x, y, z] = [offset(0)?, offset(1)?, offset(2)?];
        let value = *self.cells.get(CacheWindow::grid_index(self.dims, x, y, z))?;
        if value == CacheWindow::EMPTY {
            return Some(self.air);
        }
        Some(self.blocks.get(usize::from(value)).copied().unwrap_or(self.air))
    }
}
