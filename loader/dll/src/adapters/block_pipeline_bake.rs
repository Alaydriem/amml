use std::panic::AssertUnwindSafe;
use std::sync::atomic::{AtomicUsize, Ordering};

use amml_runtime::CacheWindow;

/// `{Block const*, BrightnessPair}` as the block region's block-and-light slot writes it (`BlockPipelineRegion.
/// getBlockAndLight`): the block, then the brightness pair (2 bytes), a zero byte and a zero dword.
type BlockAndLight = [usize; 2];
/// The block region's block-and-light slot: rcx the region, rdx the result, r8 the position from the region origin; the
/// result back in rax.
type BlockAndLightFn = unsafe extern "C" fn(usize, *mut BlockAndLight, *const [i32; 3]) -> *mut BlockAndLight;
/// The block region's extra block slot: rcx the region, rdx the position from the region origin; the block in rax.
type ExtraBlockFn = unsafe extern "C" fn(usize, *const [i32; 3]) -> usize;

// The bake whose block region slots answer from the mod's grid: the address of a `BlockPipelineBake` for the length of
// one `BlockPipeline.bake` call, else 0. The store before the game's bake (release) pairs with the loads in the slot
// functions (acquire), which may run on the game's worker threads.
static CURRENT: AtomicUsize = AtomicUsize::new(0);
// The game's block-and-light and extra block slots of the block region, which the slot functions call when no bake is
// published.
static ORIGINAL_BLOCK_AND_LIGHT: AtomicUsize = AtomicUsize::new(0);
static ORIGINAL_EXTRA_BLOCK: AtomicUsize = AtomicUsize::new(0);

/// One pipeline bake over a grid of the mod: what the loader's copy of the block region's slots answer. A position is
/// read from the region origin, the box minimum `box_min`; a grid cell that is not empty gives its palette block, any
/// other position the air block, and every block has full light. The extra block is always air: a ghost cell holds no
/// liquid.
pub struct BlockPipelineBake<'a> {
    dims: [u32; 3],
    origin: [i32; 3],
    cells: &'a [u16],
    blocks: &'a [usize],
    air: usize,
    box_min: [i32; 3],
}

impl<'a> BlockPipelineBake<'a> {
    /// Sky and block light 0Fh each, the brightness the legacy cells of a ghost get.
    pub const FULL_LIGHT: usize = 0x0F0F;

    /// The bake over the grid `cells` of `dims` at `origin` (palette `blocks`), with the region origin at `box_min`.
    pub fn new(grid: ([u32; 3], [i32; 3], &'a [u16]), blocks: &'a [usize], air: usize, box_min: [i32; 3]) -> Self {
        let (dims, origin, cells) = grid;
        Self { dims, origin, cells, blocks, air, box_min }
    }

    /// Runs `bake` with this bake published to the slot functions, then withdraws it.
    pub fn publish<R>(&self, bake: impl FnOnce() -> R) -> R {
        CURRENT.store(std::ptr::from_ref(self).expose_provenance(), Ordering::Release);
        let result = bake();
        CURRENT.store(0, Ordering::Release);
        result
    }

    /// Keeps the game's two slots that a vtable copy replaces, for a slot call with no bake published.
    pub fn keep_originals(block_and_light: usize, extra_block: usize) {
        ORIGINAL_BLOCK_AND_LIGHT.store(block_and_light, Ordering::Release);
        ORIGINAL_EXTRA_BLOCK.store(extra_block, Ordering::Release);
    }

    /// The block at the position `local` from the region origin.
    pub fn block_at(&self, local: [i32; 3]) -> usize {
        let offset = |axis: usize| -> Option<u32> {
            let world = self.box_min[axis].checked_add(local[axis])?;
            let offset = u32::try_from(world.checked_sub(self.origin[axis])?).ok()?;
            (offset < self.dims[axis]).then_some(offset)
        };
        let cell = offset(0).zip(offset(1)).zip(offset(2)).map(|((x, y), z)| [x, y, z]);
        cell.and_then(|[x, y, z]| self.cells.get(CacheWindow::grid_index(self.dims, x, y, z)))
            .filter(|value| **value != CacheWindow::EMPTY)
            .and_then(|value| self.blocks.get(usize::from(*value)).copied())
            .unwrap_or(self.air)
    }

    /// The loader's block-and-light slot of the block region.
    ///
    /// # Safety
    /// Called by the game through the loader's copy of the block region vtable, with a live result and position.
    pub unsafe extern "C" fn block_and_light_slot(
        region: usize,
        out: *mut BlockAndLight,
        pos: *const [i32; 3],
    ) -> *mut BlockAndLight {
        let answered = std::panic::catch_unwind(AssertUnwindSafe(|| {
            // SAFETY: a published bake lives for the whole bake call (`publish`); the game passes a live position.
            Self::current().map(|bake| bake.block_at(unsafe { pos.read() }))
        }));
        match answered {
            Ok(Some(block)) => {
                // SAFETY: the game passes the 10h-byte result it reads back.
                unsafe { out.write([block, Self::FULL_LIGHT]) };
                out
            }
            _ => {
                let original = ORIGINAL_BLOCK_AND_LIGHT.load(Ordering::Acquire);
                // SAFETY: the game's slot of the same signature, kept before any copy held this function.
                unsafe { std::mem::transmute::<usize, BlockAndLightFn>(original)(region, out, pos) }
            }
        }
    }

    /// The loader's extra block slot of the block region.
    ///
    /// # Safety
    /// Called by the game through the loader's copy of the block region vtable, with a live position.
    pub unsafe extern "C" fn extra_block_slot(region: usize, pos: *const [i32; 3]) -> usize {
        match std::panic::catch_unwind(|| Self::current().map(|bake| bake.air)) {
            Ok(Some(air)) => air,
            _ => {
                let original = ORIGINAL_EXTRA_BLOCK.load(Ordering::Acquire);
                // SAFETY: the game's slot of the same signature, kept before any copy held this function.
                unsafe { std::mem::transmute::<usize, ExtraBlockFn>(original)(region, pos) }
            }
        }
    }

    // The published bake.
    fn current() -> Option<&'static BlockPipelineBake<'static>> {
        let address = CURRENT.load(Ordering::Acquire);
        // SAFETY: a non-zero address is the bake `publish` published, which lives until `publish` withdraws it, after the
        // game's bake (the only caller of the slots) has returned.
        (address != 0).then(|| unsafe { &*std::ptr::with_exposed_provenance::<BlockPipelineBake<'static>>(address) })
    }
}
