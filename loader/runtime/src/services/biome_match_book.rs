use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

/// Whether each biome id takes the tint, learned as blocks are built: one atomic for each id, so the chunk build
/// threads read and write without a lock or an allocation. The answers belong to a generation; `reset` starts a new
/// one, and an answer is given only to the generation that learned it.
pub struct BiomeMatchBook {
    generation: AtomicU32,
    // The generation in the high half; in the low half 0 for no answer, else 1 plus the answer.
    cells: Box<[AtomicU64]>,
}

impl Default for BiomeMatchBook {
    fn default() -> Self {
        Self::new()
    }
}

impl BiomeMatchBook {
    /// The number of biome ids.
    pub const IDS: usize = 1 << 16;

    pub fn new() -> Self {
        Self { generation: AtomicU32::new(0), cells: (0..Self::IDS).map(|_| AtomicU64::new(0)).collect() }
    }

    /// The current generation. A build takes it before it reads the tint, and gives it to `get` and `learn`.
    pub fn begin(&self) -> u32 {
        // Pairs with the release in `reset`: what was written before the reset is seen with the new generation.
        self.generation.load(Ordering::Acquire)
    }

    /// The answer `generation` learned for `id`; `None` for none.
    pub fn get(&self, generation: u32, id: u16) -> Option<bool> {
        let cell = self.cells[usize::from(id)].load(Ordering::Relaxed);
        let answer = cell as u32;
        ((cell >> 32) as u32 == generation && answer != 0).then_some(answer == 2)
    }

    pub fn learn(&self, generation: u32, id: u16, matches: bool) {
        let cell = u64::from(generation) << 32 | (1 + u64::from(matches));
        self.cells[usize::from(id)].store(cell, Ordering::Relaxed);
    }

    /// Starts a new generation, with no answers.
    pub fn reset(&self) {
        self.generation.fetch_add(1, Ordering::Release);
    }
}
