use std::panic::AssertUnwindSafe;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard};

use crate::{BlockSourceReads, LoaderState, ObjectRead};

/// `Block const& BlockSource::getBlock(BlockPos const&) const`: rcx the block source, rdx the position; the block in rax.
type GetBlockFn = unsafe extern "C" fn(usize, *const [i32; 3]) -> usize;

// The reads of the running build: the address of a `BlockSourceReads` for the length of one `publish` call, else 0. The
// store before the build (release) pairs with the load in `get_block_slot` (acquire), which other threads may run.
static CURRENT: AtomicUsize = AtomicUsize::new(0);
// The game's `getBlock`, which the slot function calls for every read the build does not answer.
static ORIGINAL: AtomicUsize = AtomicUsize::new(0);

/// Points the block source of a mesher build at a copy of its vtable whose `getBlock` slot reads the build's grid, for
/// the length of the build, so a shape that reads its neighbours through the block source and not through the
/// tessellator's cache window (a door reads its other half with `getBlock`) reads the ghost, not the world.
///
/// The copy is made once, from `BlockSource.vtable` (the word before slot 0 and `SLOTS` slots), and kept for the process,
/// so a thread that loaded the copy before the pointer went back still calls into a live table. Its `getBlock` slot is
/// the slot that holds `BlockSource.getBlock`, found by its address. The copy answers from the grid only for the build's
/// block source on the build's thread (`BlockSourceReads`); every other call goes to the game's `getBlock`. A block source
/// whose vtable is not `BlockSource.vtable` (another class) is left as it is.
pub struct BlockSourceOverride {
    vtable: usize,
    get_block: usize,
    // The copy: the word before slot 0, then the slots; made at the first build.
    copy: Mutex<Option<Box<[usize; BlockSourceOverride::SLOTS + 1]>>>,
    refused_logged: AtomicBool,
}

impl BlockSourceOverride {
    /// The slots copied. BlockSource has 67 on 1.26.71.1 (0 to 66); the words past the last slot are read, never called.
    pub const SLOTS: usize = 128;

    /// The override of this build; `Err` names the first entry that is missing (an address of 0 counts as missing).
    pub fn new(state: &LoaderState) -> Result<Self, &'static str> {
        let address = |name: &'static str| {
            state
                .resolve(name)
                .ok()
                .and_then(|value| usize::try_from(value).ok())
                .filter(|address| *address != 0)
                .ok_or(name)
        };
        Ok(Self {
            vtable: address("BlockSource.vtable")?,
            get_block: address("BlockSource.getBlock")?,
            copy: Mutex::new(None),
            refused_logged: AtomicBool::new(false),
        })
    }

    /// Runs `build` with the block source of `reads` pointed at the vtable copy and `reads` published to the copy's
    /// `getBlock` slot, then puts the game's vtable back and withdraws `reads`, also when `build` panics (the panic then
    /// goes on). Runs `build` alone when the block source has another vtable or the copy has no `getBlock` slot.
    ///
    /// # Safety
    /// `source` is the live block source of `reads`, on the game thread.
    pub unsafe fn publish<R>(&self, source: usize, reads: &BlockSourceReads<'_>, build: impl FnOnce() -> R) -> R {
        // SAFETY: the caller's contract: a live object whose first word is its vtable.
        let game = unsafe { ObjectRead::pointer(source, 0) };
        let copy = (game == Some(self.vtable)).then(|| self.copy_address()).flatten();
        let Some(copy) = copy else {
            if !self.refused_logged.swap(true, Ordering::Relaxed) {
                curia::info!("block source reads of a build go to the world", { same_vtable: game == Some(self.vtable) });
            }
            return build();
        };
        let slot = std::ptr::with_exposed_provenance_mut::<usize>(source);
        CURRENT.store(std::ptr::from_ref(reads).expose_provenance(), Ordering::Release);
        // SAFETY: the first word of the live block source; the copy lives for the process and holds the game's slots
        // but `getBlock`, whose function calls the game's for any read the build does not answer.
        unsafe { slot.write(copy) };
        let result = std::panic::catch_unwind(AssertUnwindSafe(build));
        // SAFETY: as above; the game's vtable goes back.
        unsafe { slot.write(self.vtable) };
        CURRENT.store(0, Ordering::Release);
        result.unwrap_or_else(|panic| std::panic::resume_unwind(panic))
    }

    /// The loader's `getBlock` slot of the copy.
    ///
    /// # Safety
    /// Called by the game through the loader's copy of the BlockSource vtable, with a live position.
    pub unsafe extern "C" fn get_block_slot(source: usize, pos: *const [i32; 3]) -> usize {
        let answered = std::panic::catch_unwind(AssertUnwindSafe(|| {
            let address = CURRENT.load(Ordering::Acquire);
            if address == 0 {
                return None;
            }
            // SAFETY: a non-zero address is the reads `publish` published, which live until `publish` withdraws them,
            // after the build; the game passes a live position.
            let reads = unsafe { &*std::ptr::with_exposed_provenance::<BlockSourceReads<'static>>(address) };
            // SAFETY: as above.
            reads.answer(source, unsafe { pos.read() })
        }));
        match answered {
            Ok(Some(block)) => block,
            _ => {
                let original = ORIGINAL.load(Ordering::Acquire);
                // SAFETY: the game's `getBlock`, of this signature, kept before any copy held this function.
                unsafe { std::mem::transmute::<usize, GetBlockFn>(original)(source, pos) }
            }
        }
    }

    // The address of slot 0 of the copy, made at the first call; `None` when no slot of the game's table holds
    // `BlockSource.getBlock`.
    fn copy_address(&self) -> Option<usize> {
        let mut held = Self::lock(&self.copy);
        if let Some(table) = held.as_ref() {
            return Some(table.as_ptr().expose_provenance() + size_of::<usize>());
        }
        let mut table = Box::new([0usize; Self::SLOTS + 1]);
        for (index, word) in table.iter_mut().enumerate() {
            // SAFETY: the game's vtable lies in the image, with the word before slot 0; the words after its last slot are
            // read, never called.
            *word = unsafe { ObjectRead::value::<usize>(self.vtable - size_of::<usize>(), index * size_of::<usize>()) }
                .unwrap_or(0);
        }
        let Some(slot) = table[1..].iter().position(|word| *word == self.get_block) else {
            if !self.refused_logged.swap(true, Ordering::Relaxed) {
                curia::warn!("BlockSource vtable holds no getBlock slot, block source reads go to the world", {});
            }
            return None;
        };
        ORIGINAL.store(self.get_block, Ordering::Release);
        table[slot + 1] = Self::get_block_slot as *const () as usize;
        let address = table.as_ptr().expose_provenance() + size_of::<usize>();
        *held = Some(table);
        curia::info!("block source vtable copied", { slot: slot });
        Some(address)
    }

    // The copy holds plain words, so a lock poisoned by a panic is recovered.
    fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
        mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}
