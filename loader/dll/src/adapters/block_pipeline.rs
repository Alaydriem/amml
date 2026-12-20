use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, MutexGuard};

use amml_msvc::MsvcHeap;

use crate::{
    BlockPipelineBake, ClientAdapter, LoaderState, MeshDataLayout, ObjectRead, PipelineLayerNodeLayout,
    PipelineLayersLayout,
};

/// `BlockPipelineGraph.make`: rcx the graph pointer out, rdx the 70h-byte options.
type GraphMakeFn = unsafe extern "C" fn(*mut usize, *const [u8; BlockPipeline::OPTIONS_SIZE]) -> *mut usize;
/// `BlockPipelineGraph.dtor`: rcx the graph.
type GraphDtorFn = unsafe extern "C" fn(usize);
/// `BlockPipelineLayers.ctor`: rcx the map, rdx a u32 (0), r8 a byte.
type LayersCtorFn = unsafe extern "C" fn(*mut PipelineLayersLayout, *const u32, *const u8) -> *mut PipelineLayersLayout;
/// `BlockPipelineLayers.dtorList`: rcx the map's node list (map + 8).
type LayersDtorListFn = unsafe extern "C" fn(*mut usize);
/// `BlockPipelineInputs.make`: rcx the vector out, rdx the box, r8 the transform, r9 the chunk source.
type InputsMakeFn = unsafe extern "C" fn(*mut [usize; 3], *const [f32; 6], *const [f32; 16], usize) -> *mut [usize; 3];
/// `BlockPipeline.bake`: rcx the layer map, rdx the graph, r8 the inputs.
type BakeFn = unsafe extern "C" fn(*mut PipelineLayersLayout, usize, *const [usize; 3]);
/// The destroy function of a pipeline input entry: rcx the entry.
type InputDestroyFn = unsafe extern "C" fn(usize);

// The graph and the layer map of one world, made at its first bake: the world's epoch, the graph and the map.
type World = (u64, usize, Box<PipelineLayersLayout>);

/// The game's client block pipeline, driven by the block mesher for the cells whose block the game draws through it
/// (from 1.26.70, `minecraft:ice_crystal`). Game thread only.
///
/// `is_pipeline` makes the game's own decision (the chunk builder's and the single-block bake's): the block's pipeline
/// byte is set, the key of its block type is not in the legacy set, and the block type's gate pointer is neither gate.
///
/// `bake` runs the single-block bake's steps over a whole grid: the inputs over the interior box of the grid
/// (`BlockPipelineInputs.make`, over the chunk source of the local player's block source, identity transform), the
/// block region entry found by its type hash and pointed at a loader copy of its vtable whose block-and-light and extra
/// block slots answer from the grid (`BlockPipelineBake`), the bake into the world's layer map, then each layer's mesh
/// handed to the caller, and the inputs destroyed with their own destroy functions. The graph and the map live per world
/// and are destroyed at the world leave, on the game thread (else at the next `renderLevel`, `destroy_due`).
pub struct BlockPipeline {
    graph_make: GraphMakeFn,
    graph_dtor: GraphDtorFn,
    layers_ctor: LayersCtorFn,
    layers_dtor_list: LayersDtorListFn,
    inputs_make: InputsMakeFn,
    bake: BakeFn,
    block_type_at: usize,
    flag_at: usize,
    key_holder_at: usize,
    key_at: usize,
    gate_at: usize,
    legacy_set: usize,
    gates: [usize; 2],
    chunk_source_at: usize,
    region_type: u32,
    type_at: usize,
    mode_at: usize,
    inline_mode: u8,
    input_size: usize,
    destroy_at: usize,
    block_and_light_slot: usize,
    extra_block_slot: usize,
    // The graph and the layer map of the joined world.
    world: Mutex<Option<World>>,
    // Those of a world left off the game thread; destroyed at the next `renderLevel`.
    pending: Mutex<Option<World>>,
    // The game's block region vtable and the loader's copy of it; one per process (the vtable is the game's).
    vtable: Mutex<Option<(usize, Box<[usize; BlockPipeline::VTABLE_SLOTS]>)>>,
    logged: AtomicU32,
}

impl BlockPipeline {
    /// The size of the graph options; the single-block bake passes them zero but byte 7.
    pub const OPTIONS_SIZE: usize = 0x70;
    // The option byte the single-block bake sets (`mov rcx,100000000000000h; mov [rbp+60h],rcx`).
    const OPTION_SET: usize = 7;
    // The graph size the single-block bake frees (`mov edx,58h; call` the sized delete).
    const GRAPH_SIZE: usize = 0x58;
    /// The slots of the block region vtable the loader copies: its nine and the words after them, which no caller reads.
    pub const VTABLE_SLOTS: usize = 16;
    // The node list walk of the legacy set stops after this many nodes, more than the set holds.
    const MAX_SET_WALK: usize = 4096;
    // The FNV-1a 64 constants the decision hashes the key with.
    const FNV_BASIS: u64 = 0xCBF2_9CE4_8422_2325;
    const FNV_PRIME: u64 = 0x0000_0100_0000_01B3;
    // The layer meshes the first bakes log.
    const LOGGED_MESHES: u32 = 4;
    const IDENTITY: [f32; 16] = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];

    /// The pipeline of this build from the resolved entries; `Err` names the first entry that is missing (a function or
    /// global entry of value 0 counts as missing).
    pub fn new(state: &LoaderState) -> Result<Self, &'static str> {
        let value =
            |name: &'static str| state.resolve(name).ok().and_then(|value| usize::try_from(value).ok()).ok_or(name);
        let address =
            |name: &'static str| value(name).and_then(|address| if address == 0 { Err(name) } else { Ok(address) });
        let region_type =
            u32::try_from(value("BlockPipelineInput.regionType")?).map_err(|_| "BlockPipelineInput.regionType")?;
        let inline_mode =
            u8::try_from(value("BlockPipelineInput.inlineMode")?).map_err(|_| "BlockPipelineInput.inlineMode")?;
        // SAFETY: each address is the derived body of the named function, whose signature is the type it becomes
        // (argument registers read in the single-block bake on both gate builds).
        unsafe {
            Ok(Self {
                graph_make: std::mem::transmute::<usize, GraphMakeFn>(address("BlockPipelineGraph.make")?),
                graph_dtor: std::mem::transmute::<usize, GraphDtorFn>(address("BlockPipelineGraph.dtor")?),
                layers_ctor: std::mem::transmute::<usize, LayersCtorFn>(address("BlockPipelineLayers.ctor")?),
                layers_dtor_list: std::mem::transmute::<usize, LayersDtorListFn>(address(
                    "BlockPipelineLayers.dtorList",
                )?),
                inputs_make: std::mem::transmute::<usize, InputsMakeFn>(address("BlockPipelineInputs.make")?),
                bake: std::mem::transmute::<usize, BakeFn>(address("BlockPipeline.bake")?),
                block_type_at: value("Block.mBlockType")?,
                flag_at: value("Block.mPipelineFlag")?,
                key_holder_at: value("BlockType.mPipelineKeyHolder")?,
                key_at: value("BlockPipeline.keyOffset")?,
                gate_at: value("BlockType.mPipelineGate")?,
                legacy_set: address("BlockPipeline.legacySet")?,
                gates: [address("BlockPipeline.gateA")?, address("BlockPipeline.gateB")?],
                chunk_source_at: value("BlockSource.mChunkSource")?,
                region_type,
                type_at: value("BlockPipelineInput.typeAt")?,
                mode_at: value("BlockPipelineInput.modeAt")?,
                inline_mode,
                input_size: value("BlockPipelineInput.size")?,
                destroy_at: value("BlockPipelineInput.destroyAt")?,
                block_and_light_slot: value("BlockPipelineRegion.getBlockAndLight")?,
                extra_block_slot: value("BlockPipelineRegion.getExtraBlock")?,
                world: Mutex::new(None),
                pending: Mutex::new(None),
                vtable: Mutex::new(None),
                logged: AtomicU32::new(0),
            })
        }
    }

    /// Whether the game draws `block` through the pipeline.
    ///
    /// # Safety
    /// `block` is a live game block; game thread.
    pub unsafe fn is_pipeline(&self, block: usize) -> bool {
        // SAFETY: a live block holds its block type at `mBlockType` and the pipeline byte at the flag offset; a live
        // block type holds the key holder and the gate pointer; the key holder holds the key.
        unsafe {
            let Some(block_type) = ObjectRead::pointer(block, self.block_type_at) else { return false };
            if ObjectRead::value::<u8>(block, self.flag_at).unwrap_or(0) == 0 {
                return false;
            }
            let key = ObjectRead::pointer(block_type, self.key_holder_at)
                .and_then(|holder| ObjectRead::value::<u32>(holder, self.key_at));
            if key.is_some_and(|key| self.in_legacy_set(key)) {
                return false;
            }
            let gate = ObjectRead::value::<usize>(block_type, self.gate_at).unwrap_or(0);
            !self.gates.iter().any(|global| ObjectRead::value::<usize>(*global, 0) == Some(gate))
        }
    }

    // Whether `key` is in the game's legacy set: its bucket by FNV-1a of the key's bytes, then the bucket's nodes from
    // the last back to the first, as the game walks them.
    //
    // Safety: the legacy set global is the live MSVC `unordered_set<int>`; game thread.
    unsafe fn in_legacy_set(&self, key: u32) -> bool {
        let hash = key
            .to_le_bytes()
            .iter()
            .fold(Self::FNV_BASIS, |hash, byte| (hash ^ u64::from(*byte)).wrapping_mul(Self::FNV_PRIME));
        // SAFETY: the set's head (+8), bucket vector (+18h) and mask (+30h); each bucket is two node pointers; each node
        // holds its previous node at +8 and its key at +10h.
        unsafe {
            let Some(head) = ObjectRead::value::<usize>(self.legacy_set, 8) else { return false };
            let Some(buckets) = ObjectRead::pointer(self.legacy_set, 0x18) else { return false };
            let mask = ObjectRead::value::<u64>(self.legacy_set, 0x30).unwrap_or(0);
            let Ok(bucket) = usize::try_from(hash & mask) else { return false };
            let pair = buckets + bucket * 16;
            let (Some(low), Some(mut node)) =
                (ObjectRead::value::<usize>(pair, 0), ObjectRead::value::<usize>(pair, 8))
            else {
                return false;
            };
            if node == head {
                return false;
            }
            for _ in 0..Self::MAX_SET_WALK {
                if ObjectRead::value::<u32>(node, 0x10) == Some(key) {
                    return node != head;
                }
                if node == low {
                    return false;
                }
                node = ObjectRead::value::<usize>(node, 8).unwrap_or(low);
            }
            false
        }
    }

    /// Bakes the pipeline blocks of the grid `cells` of `dims` at `origin` (palette `blocks`, `air` the air block of the
    /// world of `epoch`) and gives each render layer's mesh to `take`. False, with nothing given, when the block source
    /// has no chunk source, the game heap gives no graph or the inputs hold no block region.
    ///
    /// # Safety
    /// Game thread, inside `renderLevel`; `source` is the live block source of the local player of the world of `epoch`;
    /// every block is a live game block of that world; `heap` is the game's allocator.
    #[allow(clippy::too_many_arguments)]
    pub unsafe fn bake(
        &self,
        source: usize,
        epoch: u64,
        grid: ([u32; 3], [i32; 3], &[u16]),
        blocks: &[usize],
        air: usize,
        heap: &MsvcHeap,
        mut take: impl FnMut(i32, &MeshDataLayout),
    ) -> bool {
        let (dims, origin, _) = grid;
        // SAFETY: a live block source holds its chunk source at `mChunkSource`.
        let Some(chunk_source) = (unsafe { ObjectRead::pointer(source, self.chunk_source_at) }) else { return false };
        let mut world = Self::lock(&self.world);
        // SAFETY: game thread, the heap is the game's.
        let Some((_, graph, layers)) = (unsafe { self.world_objects(&mut world, epoch, heap) }) else { return false };
        let box_min = Self::box_min(origin);
        let box_max: [i32; 3] =
            std::array::from_fn(|axis| origin[axis] + i32::try_from(dims[axis]).unwrap_or(i32::MAX) - 1);
        let bounds = [
            box_min[0] as f32,
            box_min[1] as f32,
            box_min[2] as f32,
            box_max[0] as f32,
            box_max[1] as f32,
            box_max[2] as f32,
        ];
        let mut inputs = [0usize; 3];
        let transform = Self::IDENTITY;
        // SAFETY: the inputs builder of this build with a zeroed vector, the box, the transform and a live chunk source.
        unsafe { (self.inputs_make)(&raw mut inputs, &raw const bounds, &raw const transform, chunk_source) };
        // SAFETY: the vector holds entries the builder made, of `input_size` bytes each.
        let swapped = unsafe { self.point_region_at_grid(&inputs) };
        if swapped {
            let bake = BlockPipelineBake::new(grid, blocks, air, box_min);
            let layers_at = std::ptr::from_mut::<PipelineLayersLayout>(&mut **layers);
            // SAFETY: the bake of this build with the world's map, its graph and the live inputs.
            bake.publish(|| unsafe { (self.bake)(layers_at, *graph, &raw const inputs) });
            // SAFETY: the map was just filled by the bake; its nodes live until the next bake or the world leave.
            unsafe { self.give_layers(layers, box_min, &mut take) };
        } else {
            curia::warn!("pipeline inputs hold no block region", {});
        }
        // SAFETY: the entries the builder made, each destroyed once, then the vector's block freed on the game heap.
        unsafe { self.destroy_inputs(&inputs, heap) };
        swapped
    }

    /// The minimum of the box a bake of the grid at `origin` covers, its region origin: the grid's first inner cell. The
    /// baked positions are from this point (read in game on 1.26.71: an icicle's quads lie in 0..16 for a grid at a
    /// section corner).
    pub fn box_min(origin: [i32; 3]) -> [i32; 3] {
        origin.map(|axis| axis + 1)
    }

    // The world's graph and map, made when there are none for `epoch` (an older world's are destroyed first).
    //
    // Safety: game thread; `heap` is the game's allocator.
    unsafe fn world_objects<'a>(
        &self,
        world: &'a mut Option<World>,
        epoch: u64,
        heap: &MsvcHeap,
    ) -> Option<&'a mut World> {
        if world.as_ref().is_some_and(|(made_in, _, _)| *made_in != epoch)
            && let Some(old) = world.take()
        {
            // SAFETY: objects this pipeline made, out of the slot, on the game thread.
            unsafe { self.destroy(old, heap) };
        }
        if world.is_none() {
            let mut options = [0u8; Self::OPTIONS_SIZE];
            options[Self::OPTION_SET] = 1;
            let mut graph = 0usize;
            // SAFETY: the graph maker of this build with a pointer out and the options of the single-block bake.
            unsafe { (self.graph_make)(&raw mut graph, &raw const options) };
            if graph == 0 {
                curia::warn!("pipeline graph not made", {});
                return None;
            }
            let mut layers = Box::new(PipelineLayersLayout::zeroed());
            let (zero, flag) = (0u32, 0u8);
            // SAFETY: the map constructor of this build over the loader's 40h bytes, as the single-block bake calls it.
            unsafe { (self.layers_ctor)(&raw mut *layers, &raw const zero, &raw const flag) };
            curia::info!("pipeline graph made", { epoch: epoch });
            *world = Some((epoch, graph, layers));
        }
        world.as_mut()
    }

    // Finds the block region among the inputs by its type hash and points it at the loader's vtable copy. False when no
    // entry holds a block region.
    //
    // Safety: `inputs` is a live vector of input entries of `input_size` bytes.
    unsafe fn point_region_at_grid(&self, inputs: &[usize; 3]) -> bool {
        let [first, last, _] = *inputs;
        if first == 0 || self.input_size == 0 {
            return false;
        }
        for entry in (first..last).step_by(self.input_size) {
            // SAFETY: each entry holds its type hash, its mode and its storage.
            let region = unsafe {
                if ObjectRead::value::<u32>(entry, self.type_at) != Some(self.region_type) {
                    continue;
                }
                let storage = if ObjectRead::value::<u8>(entry, self.mode_at) == Some(self.inline_mode) {
                    Some(entry)
                } else {
                    ObjectRead::pointer(entry, 0)
                };
                storage.and_then(|storage| ObjectRead::pointer(storage, 0))
            };
            let Some(region) = region else { continue };
            // SAFETY: a live region object; its first word is its vtable.
            let Some(game) = (unsafe { ObjectRead::pointer(region, 0) }) else { continue };
            let copy = self.vtable_copy(game);
            // SAFETY: the region is a live object of the inputs; the copy lives for the process and holds the game's
            // slots but the two block slots.
            unsafe { std::ptr::with_exposed_provenance_mut::<usize>(region).write(copy) };
            return true;
        }
        false
    }

    // The address of the loader's copy of the block region vtable `game`, made at the first call.
    fn vtable_copy(&self, game: usize) -> usize {
        let mut held = Self::lock(&self.vtable);
        if let Some((copied, table)) = held.as_ref()
            && *copied == game
        {
            return table.as_ptr().expose_provenance();
        }
        let mut table = Box::new([0usize; Self::VTABLE_SLOTS]);
        for (slot, word) in table.iter_mut().enumerate() {
            // SAFETY: the game's vtable lies in the image; the words after its nine slots are read, never called.
            *word = unsafe { ObjectRead::value::<usize>(game, slot * 8) }.unwrap_or(0);
        }
        BlockPipelineBake::keep_originals(table[self.block_and_light_slot], table[self.extra_block_slot]);
        table[self.block_and_light_slot] = BlockPipelineBake::block_and_light_slot as *const () as usize;
        table[self.extra_block_slot] = BlockPipelineBake::extra_block_slot as *const () as usize;
        let address = table.as_ptr().expose_provenance();
        *held = Some((game, table));
        curia::info!("pipeline region vtable copied", {});
        address
    }

    // Gives each layer mesh of the map to `take`, and logs the first ones.
    //
    // Safety: the map was built by the constructor and filled by the bake.
    unsafe fn give_layers(
        &self,
        layers: &PipelineLayersLayout,
        box_min: [i32; 3],
        take: &mut impl FnMut(i32, &MeshDataLayout),
    ) {
        let head = layers.head;
        if head == 0 {
            return;
        }
        // SAFETY: the head node's next is the first node.
        let mut node = unsafe { ObjectRead::value::<usize>(head, 0) }.unwrap_or(head);
        for _ in 0..layers.size {
            if node == head || node == 0 {
                break;
            }
            // SAFETY: a node of the map's list, of the node mirror's layout.
            let entry = unsafe { &*std::ptr::with_exposed_provenance::<PipelineLayerNodeLayout>(node) };
            let mesh = &entry.mesh_data;
            if self.logged.fetch_add(1, Ordering::Relaxed) < Self::LOGGED_MESHES {
                curia::info!("pipeline layer baked", {
                    layer: entry.layer,
                    mode: mesh.mode,
                    vertices: mesh.positions.len(),
                    indices: mesh.indices.len(),
                    min: format!("{:?}", mesh.aabb[0]),
                    max: format!("{:?}", mesh.aabb[1]),
                    box_min: format!("{box_min:?}")
                });
            }
            take(i32::from(entry.layer), mesh);
            node = entry.next;
        }
    }

    // Destroys each input entry with its own destroy function and frees the vector's block.
    //
    // Safety: `inputs` is a live vector of input entries of `input_size` bytes from `heap`; destroyed once.
    unsafe fn destroy_inputs(&self, inputs: &[usize; 3], heap: &MsvcHeap) {
        let [first, last, end] = *inputs;
        if first == 0 {
            return;
        }
        if self.input_size != 0 {
            for entry in (first..last).step_by(self.input_size) {
                // SAFETY: each entry holds its destroy function, called with the entry, as the single-block bake does.
                unsafe {
                    if let Some(destroy) = ObjectRead::pointer(entry, self.destroy_at) {
                        std::mem::transmute::<usize, InputDestroyFn>(destroy)(entry);
                    }
                }
            }
        }
        // SAFETY: the vector's block came from the game heap, `end - first` bytes.
        unsafe { heap.deallocate(std::ptr::with_exposed_provenance_mut::<u8>(first), end - first) };
    }

    /// The world is left: its graph and map are destroyed now on the game thread (`on_game_thread`), else at the next
    /// `renderLevel` (`destroy_due`).
    pub fn world_left(&self, on_game_thread: bool) {
        let Some(world) = Self::lock(&self.world).take() else { return };
        if on_game_thread {
            // SAFETY: objects this pipeline made, out of the slot, on the game thread.
            unsafe { self.destroy(world, &Self::heap()) };
        } else {
            *Self::lock(&self.pending) = Some(world);
        }
    }

    /// Whether a world's objects wait for `destroy_due`.
    pub fn has_due(&self) -> bool {
        Self::lock(&self.pending).is_some()
    }

    /// On the `renderLevel` thread: destroys the objects of a world left off that thread.
    pub fn destroy_due(&self) {
        if let Some(world) = Self::lock(&self.pending).take() {
            // SAFETY: objects this pipeline made, out of the slot, on the game thread.
            unsafe { self.destroy(world, &Self::heap()) };
        }
    }

    // Destroys a world's map (its bucket vector, then its node list) and graph (its destructor, then its 58h bytes).
    //
    // Safety: objects `world_objects` made, destroyed once, on the game thread; `heap` is the game's allocator.
    unsafe fn destroy(&self, world: World, heap: &MsvcHeap) {
        let (_, graph, mut layers) = world;
        let [first, _, end] = layers.buckets;
        // SAFETY: the map's bucket vector and node list, built by the constructor on the game heap; the graph the maker
        // gave, of 58h bytes from the game heap.
        unsafe {
            if first != 0 {
                heap.deallocate(std::ptr::with_exposed_provenance_mut::<u8>(first), end - first);
                layers.buckets = [0; 3];
            }
            (self.layers_dtor_list)(&raw mut layers.head);
            (self.graph_dtor)(graph);
            heap.deallocate(std::ptr::with_exposed_provenance_mut::<u8>(graph), Self::GRAPH_SIZE);
        }
        curia::info!("pipeline graph destroyed", {});
    }

    // The game's allocator.
    fn heap() -> MsvcHeap {
        MsvcHeap::new(ClientAdapter::heap_new, ClientAdapter::heap_delete)
    }

    // The slots hold plain addresses and boxes, so a lock poisoned by a panic is recovered.
    fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
        mutex.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}
