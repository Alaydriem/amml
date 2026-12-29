use std::sync::atomic::{AtomicUsize, Ordering};

/// Whether each block type is leaves, learned as blocks are built: one atomic word for each slot, so the chunk build
/// threads read and write without a lock or an allocation. An answer is kept by the address of the block type.
///
/// `SLOTS` answers are held. An address has `PROBES` slots it can lie in; when others hold them all, the first of them
/// is taken over, and that type is read again when it is next met.
pub struct TintLeafBook {
    // 0 for an empty slot, else the address of a block type with bit 0 set for leaves.
    slots: Box<[AtomicUsize]>,
}

impl Default for TintLeafBook {
    fn default() -> Self {
        Self::new()
    }
}

impl TintLeafBook {
    /// The most answers held.
    pub const SLOTS: usize = 1 << 13;
    /// The slots an address can lie in: its home slot and the ones after it.
    pub const PROBES: usize = 8;
    // The bits of a slot index.
    const INDEX_BITS: u32 = Self::SLOTS.trailing_zeros();
    const LEAF: usize = 1;

    pub fn new() -> Self {
        Self { slots: (0..Self::SLOTS).map(|_| AtomicUsize::new(0)).collect() }
    }

    /// Whether `name`, the full name of a block type, is that of leaves.
    pub fn is_leaf_name(name: &str) -> bool {
        name.ends_with("_leaves")
            || name.ends_with("_leaves_flowered")
            || matches!(name, "minecraft:leaves" | "minecraft:leaves2")
    }

    /// The answer learned for the block type at `address`, which is even, as every object address is; `None` for none.
    pub fn get(&self, address: usize) -> Option<bool> {
        for slot in self.probes(address) {
            let held = slot.load(Ordering::Relaxed);
            if held == 0 {
                return None;
            }
            if held & !Self::LEAF == address {
                return Some(held & Self::LEAF != 0);
            }
        }
        None
    }

    pub fn learn(&self, address: usize, leaf: bool) {
        let entry = address | usize::from(leaf);
        for slot in self.probes(address) {
            let held = slot.load(Ordering::Relaxed);
            if held == 0 || held & !Self::LEAF == address {
                slot.store(entry, Ordering::Relaxed);
                return;
            }
        }
        if let Some(first) = self.probes(address).next() {
            first.store(entry, Ordering::Relaxed);
        }
    }

    /// Forgets every answer: another block type may come to lie at an address.
    pub fn reset(&self) {
        for slot in &self.slots {
            slot.store(0, Ordering::Relaxed);
        }
    }

    /// The first slot the answer for `address` can lie in, the one that is taken over when `PROBES` slots from it hold
    /// other addresses.
    pub fn home_slot(address: usize) -> usize {
        // Fibonacci hashing: the high bits of the product differ for addresses that are close together.
        ((address as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> (u64::BITS - Self::INDEX_BITS)) as usize
    }

    // The slots of `address`, in the order they are looked at.
    fn probes(&self, address: usize) -> impl Iterator<Item = &AtomicUsize> {
        let home = Self::home_slot(address);
        (0..Self::PROBES).map(move |step| &self.slots[(home + step) % Self::SLOTS])
    }
}
