use std::cell::Cell;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicPtr, Ordering};

use amml_runtime::TintSeason;

use crate::{BiomeTintAdapter, Boundary, SessionHook, TessellatorLayout, TintSection};

/// `void RenderChunkBuilder::build(..)`: rcx the builder, rdx the render chunk, r8 (which the body does not read), r9,
/// a bool at entry rsp+28h and a pointer at rsp+30h. The detour passes all six on as whole registers and stack slots.
type BuildFn = unsafe extern "C" fn(usize, usize, u64, u64, u64, usize);
/// `BlockTessellator::tessellateOpaqueCube(Tessellator&, Block const&, BlockPos const&, scratch)`: rcx this, rdx the
/// tessellator, r8 the block, r9 the position, the scratch buffer at entry rsp+28h; what rax holds comes back.
type CubeFn = unsafe extern "C" fn(usize, *mut TessellatorLayout, usize, *const [i32; 3], usize) -> u64;
/// `bool BlockTessellator::tessellateInWorld(Tessellator&, Block const&, BlockPos const&, bool)`: as `CubeFn` with the
/// flag in the stack slot, passed on whole, and the bool in al.
type WorldFn = unsafe extern "C" fn(usize, *mut TessellatorLayout, usize, *const [i32; 3], u64) -> u64;

/// `BlockRenderLayer LeafBlock::getRenderLayer(Block const&, BlockSource&, BlockPos const&) const`: rcx the block type,
/// rdx the block, r8 the block source, r9 the position, the layer in al.
type LayerFn = unsafe extern "C" fn(usize, usize, usize, *const [i32; 3]) -> u64;

static LAYER: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());
static BUILD: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());
static CUBE: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());
static WORLD: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());
// Whether a tint is set: the one read a block costs when none is.
static TINTED: AtomicBool = AtomicBool::new(false);

thread_local! {
    // The section of the chunk build that runs on this thread. A block function takes it for its own length, so a
    // block function the game calls from inside another one does not paint.
    static SECTION: Cell<Option<TintSection>> = const { Cell::new(None) };
    // The same section for the leaf render layer, which the build asks outside and inside the block functions.
    static LEAVES: Cell<Option<TintSection>> = const { Cell::new(None) };
}

/// The detours of the biome tint: the chunk build opens and closes a section on its thread, the two block
/// tessellation functions paint inside it, and in it a snowy leaf block of the biome gets the render layer of leaves
/// without snow; every other thread and biome gets the game's answer. The hooked functions are never called inside
/// `Boundary::run`; a panic in
/// the loader's own work is stopped there and leaves the game's mesh.
pub struct BiomeTintDetours;

impl BiomeTintDetours {
    pub const BUILD: &'static str = "RenderChunkBuilder.build";
    pub const CUBE: &'static str = "BlockTessellator.tessellateOpaqueCube";
    pub const WORLD: &'static str = "BlockTessellator.tessellateInWorld";
    pub const LAYER: &'static str = "LeafBlock.getRenderLayer";

    pub fn layer_hook() -> SessionHook {
        Self::hook(Self::LAYER, Self::leaf_layer as LayerFn as *const c_void, &LAYER)
    }

    pub fn build_hook() -> SessionHook {
        Self::hook(Self::BUILD, Self::build as BuildFn as *const c_void, &BUILD)
    }

    pub fn cube_hook() -> SessionHook {
        Self::hook(Self::CUBE, Self::cube as CubeFn as *const c_void, &CUBE)
    }

    pub fn world_hook() -> SessionHook {
        Self::hook(Self::WORLD, Self::in_world as WorldFn as *const c_void, &WORLD)
    }

    pub(crate) fn set_tinted(tinted: bool) {
        TINTED.store(tinted, Ordering::Relaxed);
    }

    /// Whether a tint is set.
    pub(crate) fn is_tinted() -> bool {
        TINTED.load(Ordering::Relaxed)
    }

    fn hook(entry: &'static str, detour: *const c_void, original: &'static AtomicPtr<c_void>) -> SessionHook {
        SessionHook { entry, vtable: None, detour, original }
    }

    // The original behind `slot`, as a function of type `F`.
    //
    // Safety: the hook of `slot` is installed and its target has the signature `F`.
    unsafe fn original<F: Copy>(slot: &AtomicPtr<c_void>) -> F {
        const { assert!(std::mem::size_of::<F>() == std::mem::size_of::<*mut c_void>()) };
        let address = slot.load(Ordering::Acquire);
        // SAFETY: the engine set the slot before it moved the thunk to the detour that calls this; the caller
        // guarantees the signature, which is pointer sized.
        unsafe { std::mem::transmute_copy::<*mut c_void, F>(&address) }
    }

    unsafe extern "C" fn build(builder: usize, chunk: usize, third: u64, fourth: u64, fifth: u64, sixth: usize) {
        // SAFETY: the hook on the build is installed, so its slot holds a `BuildFn`.
        let original = unsafe { Self::original::<BuildFn>(&BUILD) };
        let section = if TINTED.load(Ordering::Relaxed) {
            Boundary::run(None, || BiomeTintAdapter::with(None, BiomeTintAdapter::section))
        } else {
            None
        };
        // A build inside a build gets its own section; the outer one comes back after it. Nothing between the two
        // swaps can unwind: the original is `extern "C"`.
        let leaves = section.clone().filter(|_| !LAYER.load(Ordering::Relaxed).is_null());
        let outer_leaves = LEAVES.replace(leaves);
        let outer = SECTION.replace(section);
        // SAFETY: the game's own arguments, passed on unchanged.
        unsafe { original(builder, chunk, third, fourth, fifth, sixth) };
        LEAVES.set(outer_leaves);
        if SECTION.replace(outer).is_some() {
            Boundary::run((), || BiomeTintAdapter::with((), BiomeTintAdapter::section_closed));
        }
    }

    unsafe extern "C" fn leaf_layer(block_type: usize, block: usize, region: usize, pos: *const [i32; 3]) -> u64 {
        // SAFETY: the hook on the leaf layer is installed, so its slot holds a `LayerFn`.
        let original = unsafe { Self::original::<LayerFn>(&LAYER) };
        // SAFETY: the game's own arguments, passed on unchanged.
        let layer = unsafe { original(block_type, block, region, pos) };
        // `TINTED` is not asked: a build keeps the answer it started with, as its season colours follow this one.
        if region == 0 || pos.is_null() {
            return layer;
        }
        // The layer is the low byte of what rax holds.
        let snowy = layer as u8;
        let bare = TintSeason::without_snow(snowy);
        if bare == snowy {
            return layer;
        }
        let Some(mut section) = LEAVES.take() else { return layer };
        let tinted = Boundary::run(false, || {
            // SAFETY: the game gave a live position and the block source of the build that runs on this thread.
            BiomeTintAdapter::with(false, |adapter| unsafe { adapter.is_tinted_at(&mut section, region, pos.read()) })
        });
        LEAVES.set(Some(section));
        if tinted { u64::from(bare) } else { layer }
    }

    unsafe extern "C" fn cube(
        this: usize,
        list: *mut TessellatorLayout,
        block: usize,
        pos: *const [i32; 3],
        scratch: usize,
    ) -> u64 {
        // SAFETY: the hook on the cube function is installed, so its slot holds a `CubeFn`.
        let original = unsafe { Self::original::<CubeFn>(&CUBE) };
        // SAFETY: the game's own arguments, passed on unchanged; a second call draws the same block into the same
        // list, for a line.
        let call = || unsafe { original(this, list, block, pos, scratch) };
        // SAFETY: the game's own arguments of a block tessellation.
        unsafe { Self::block(this, list, block, pos, call) }
    }

    unsafe extern "C" fn in_world(
        this: usize,
        list: *mut TessellatorLayout,
        block: usize,
        pos: *const [i32; 3],
        flag: u64,
    ) -> u64 {
        // SAFETY: the hook on `tessellateInWorld` is installed, so its slot holds a `WorldFn`.
        let original = unsafe { Self::original::<WorldFn>(&WORLD) };
        // SAFETY: as in `cube`.
        let call = || unsafe { original(this, list, block, pos, flag) };
        // SAFETY: the game's own arguments of a block tessellation.
        unsafe { Self::block(this, list, block, pos, call) }
    }

    // Draws a block with `call` and paints it when a section is open on this thread.
    //
    // Safety: the arguments are those the game gave a block tessellation function, and `call` makes that call.
    unsafe fn block(
        this: usize,
        list: *mut TessellatorLayout,
        block: usize,
        pos: *const [i32; 3],
        call: impl Fn() -> u64,
    ) -> u64 {
        if !TINTED.load(Ordering::Relaxed) || this == 0 || list.is_null() || block == 0 || pos.is_null() {
            return call();
        }
        let Some(mut section) = SECTION.take() else { return call() };
        let result = match BiomeTintAdapter::get() {
            // SAFETY: the function's contract; the section belongs to the build that runs on this thread.
            Some(adapter) => unsafe { adapter.paint(&mut section, this, list, block, pos, call) },
            None => call(),
        };
        SECTION.set(Some(section));
        result
    }
}
