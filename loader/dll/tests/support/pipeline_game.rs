use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use amml_data::{EntryKind, Resolved};

use super::{ChunkGame, ChunkKind, FakeVtable, Harness, HeapProbe};

// The pipeline calls, one line each, in order.
static LOG: Mutex<Vec<String>> = Mutex::new(Vec::new());
// The legacy set: load factor, head, size, buckets (first, last, end), mask, bucket count; its head node (next, prev,
// key) and its buckets (eight pairs of node pointers); one node per key of a test.
static SET: [AtomicU64; 8] = [const { AtomicU64::new(0) }; 8];
static SET_HEAD: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
static BUCKETS: [AtomicU64; 16] = [const { AtomicU64::new(0) }; 16];
static NODES: [[AtomicU64; 3]; 4] = [const { [const { AtomicU64::new(0) }; 3] }; 4];
// The two gate globals, each holding a pointer value.
static GATE_A: [u64; 1] = [0xA0A0];
static GATE_B: [u64; 1] = [0xB0B0];
// The key holder of each stand-in block type: the key at +8.
static KEYS: [[AtomicU64; 2]; ChunkGame::KINDS] = [const { [const { AtomicU64::new(0) }; 2] }; ChunkGame::KINDS];
// The stand-in vtable of the game's block region: the destructor, block-and-light, block, extra block and five more.
static REGION_VTABLE: FakeVtable<9> = FakeVtable([
    PipelineGame::unused as *const (),
    PipelineGame::game_block_and_light as *const (),
    PipelineGame::unused as *const (),
    PipelineGame::game_extra_block as *const (),
    PipelineGame::unused as *const (),
    PipelineGame::unused as *const (),
    PipelineGame::unused as *const (),
    PipelineGame::unused as *const (),
    PipelineGame::unused as *const (),
]);

/// Stand-ins with the game signatures for the client block pipeline: the decision's fields and globals over the
/// stand-in blocks of `ChunkGame`, the graph, the layer map, the inputs (a box entry and a block region entry) and a
/// bake that reads every position of the box through the block region's vtable (as the game's block gather node does)
/// and writes, for each block marked as a pipeline block, its top face as two indexed triangles in render layer 11, from
/// the box minimum (as the game's bake writes them), coloured `BAKED_COLOR`.
pub struct PipelineGame;

impl PipelineGame {
    /// The render layer the stand-in bake writes.
    pub const LAYER: u8 = 11;
    /// The colour of each baked vertex (alpha highest).
    pub const BAKED_COLOR: u32 = 0xFF80_40C0;
    // The offsets of the stand-ins: the pipeline byte in a block (word 2), the key holder and gate pointer in a block
    // type (words 14 and 16), the key in its holder.
    const FLAG_AT: u64 = 0x10;
    const KEY_HOLDER_AT: u64 = 0x70;
    const KEY_AT: u64 = 0x8;
    const GATE_AT: u64 = 0x80;
    const REGION_TYPE: u32 = 0x6CC9_4552;
    const BOX_TYPE: u32 = 0xE961_A83A;
    const ENTRY: usize = 0x28;
    const NODE: usize = 0x190;
    const GRAPH: usize = 0x58;
    // The region object: its vtable, then the box minimum at 180h and the box size at 18Ch.
    const REGION: usize = 0x198;

    /// The pipeline entries, but `without`; clears the log and marks no block.
    pub fn entries(without: &[&str]) -> Vec<(&'static str, Resolved)> {
        LOG.lock().unwrap().clear();
        Self::set_legacy(&[]);
        for (kind, key) in KEYS.iter().enumerate() {
            ChunkGame::set_block_word(kind, 2, 0);
            key[1].store(0, Ordering::SeqCst);
            ChunkGame::set_type_word(kind, 14, std::ptr::from_ref(key).addr() as u64);
            ChunkGame::set_type_word(kind, 16, 0);
        }
        let function = |address: usize| (EntryKind::Function, address as u64 - Harness::BASE);
        let global = |address: usize| (EntryKind::Global, address as u64 - Harness::BASE);
        let field = |value: u64| (EntryKind::Field, value);
        let all = [
            ("Block.mPipelineFlag", field(Self::FLAG_AT)),
            ("BlockType.mPipelineKeyHolder", field(Self::KEY_HOLDER_AT)),
            ("BlockPipeline.keyOffset", field(Self::KEY_AT)),
            ("BlockType.mPipelineGate", field(Self::GATE_AT)),
            ("BlockPipeline.legacySet", global(std::ptr::from_ref(&SET).addr())),
            ("BlockPipeline.gateA", global(GATE_A.as_ptr().addr())),
            ("BlockPipeline.gateB", global(GATE_B.as_ptr().addr())),
            ("BlockPipelineGraph.make", function(Self::graph_make as *const () as usize)),
            ("BlockPipelineGraph.dtor", function(Self::graph_dtor as *const () as usize)),
            ("BlockPipelineLayers.ctor", function(Self::layers_ctor as *const () as usize)),
            ("BlockPipelineLayers.dtorList", function(Self::layers_dtor_list as *const () as usize)),
            ("BlockPipelineInputs.make", function(Self::inputs_make as *const () as usize)),
            ("BlockPipelineInput.regionType", field(u64::from(Self::REGION_TYPE))),
            ("BlockPipelineInput.typeAt", field(0x20)),
            ("BlockPipelineInput.modeAt", field(0x24)),
            ("BlockPipelineInput.inlineMode", field(2)),
            ("BlockPipelineInput.size", field(Self::ENTRY as u64)),
            ("BlockPipelineInput.destroyAt", field(0x18)),
            ("BlockPipeline.bake", function(Self::bake as *const () as usize)),
            ("BlockPipelineRegion.getBlockAndLight", (EntryKind::VSlot, 1)),
            ("BlockPipelineRegion.getExtraBlock", (EntryKind::VSlot, 3)),
            ("BlockSource.mChunkSource", field(0)),
        ];
        all.into_iter()
            .filter(|(name, _)| !without.contains(name))
            .map(|(name, (kind, value))| (name, Resolved { kind, value, recipes_agreeing: 2 }))
            .collect()
    }

    /// The pipeline calls so far.
    pub fn log() -> Vec<String> {
        LOG.lock().unwrap().clone()
    }

    fn record(line: String) {
        LOG.lock().unwrap().push(line);
    }

    /// Marks the stand-in block of `kind` as a pipeline block (its pipeline byte set, key `key`).
    pub fn mark(kind: ChunkKind, key: u32) {
        ChunkGame::set_block_word(kind as usize, 2, 1);
        KEYS[kind as usize][1].store(u64::from(key), Ordering::SeqCst);
    }

    /// Fills the legacy set with `keys` (at most four, each in its own bucket).
    pub fn set_legacy(keys: &[u32]) {
        let head = std::ptr::from_ref(&SET_HEAD).addr() as u64;
        SET_HEAD[0].store(head, Ordering::SeqCst);
        SET_HEAD[1].store(head, Ordering::SeqCst);
        for bucket in &BUCKETS {
            bucket.store(head, Ordering::SeqCst);
        }
        for (node, key) in NODES.iter().zip(keys) {
            let hash = key.to_le_bytes().iter().fold(0xCBF2_9CE4_8422_2325u64, |hash, byte| {
                (hash ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01B3)
            });
            let bucket = (hash & 7) as usize;
            assert_eq!(BUCKETS[bucket * 2].load(Ordering::SeqCst), head, "two test keys share a bucket");
            let address = std::ptr::from_ref(node).addr() as u64;
            node[0].store(head, Ordering::SeqCst);
            node[1].store(head, Ordering::SeqCst);
            node[2].store(u64::from(*key), Ordering::SeqCst);
            BUCKETS[bucket * 2].store(address, Ordering::SeqCst);
            BUCKETS[bucket * 2 + 1].store(address, Ordering::SeqCst);
        }
        SET[1].store(head, Ordering::SeqCst);
        SET[2].store(keys.len() as u64, Ordering::SeqCst);
        SET[3].store(std::ptr::from_ref(&BUCKETS).addr() as u64, Ordering::SeqCst);
        SET[6].store(7, Ordering::SeqCst);
    }

    extern "C" fn unused() -> usize {
        0
    }

    // The game's block-and-light slot: the world's air with no light.
    extern "C" fn game_block_and_light(_region: usize, out: *mut [usize; 2], _pos: *const [i32; 3]) -> *mut [usize; 2] {
        Self::record("game block and light".to_string());
        // SAFETY: the caller's 16-byte result.
        unsafe { out.write([ChunkGame::air(), 0]) };
        out
    }

    extern "C" fn game_extra_block(_region: usize, _pos: *const [i32; 3]) -> usize {
        Self::record("game extra block".to_string());
        ChunkGame::block(ChunkKind::Water)
    }

    extern "C" fn graph_make(out: *mut usize, options: *const [u8; 0x70]) -> *mut usize {
        // SAFETY: the loader passes its options and a word out.
        let options = unsafe { options.read() };
        let set: Vec<usize> = (0..0x70).filter(|index| options[*index] != 0).collect();
        Self::record(format!("graph make set={set:?}"));
        // SAFETY: a block of the graph's size from the stand-in game heap.
        unsafe { out.write(HeapProbe::alloc(Self::GRAPH) as usize) };
        out
    }

    extern "C" fn graph_dtor(_graph: usize) {
        Self::record("graph dtor".to_string());
    }

    // The map: a head node linked to itself and eight empty buckets, all on the stand-in game heap.
    extern "C" fn layers_ctor(map: *mut [u64; 8], _zero: *const u32, _flag: *const u8) -> *mut [u64; 8] {
        Self::record("layers ctor".to_string());
        // SAFETY: blocks of the stand-in game heap; the loader passes its 40h bytes.
        unsafe {
            let head = HeapProbe::alloc(Self::NODE) as usize;
            std::ptr::write_bytes(head as *mut u8, 0, Self::NODE);
            (head as *mut [usize; 2]).write([head, head]);
            let buckets = HeapProbe::alloc(0x80) as u64;
            map.write([0x3F80_0000, head as u64, 0, buckets, buckets + 0x80, buckets + 0x80, 7, 8]);
        }
        map
    }

    extern "C" fn layers_dtor_list(list: *mut [usize; 2]) {
        // SAFETY: the loader passes the map's list; its nodes are the stand-in's.
        let head = unsafe { list.read() }[0];
        Self::clear(head);
        // SAFETY: the head came from the stand-in game heap.
        unsafe { HeapProbe::free(head as *mut u8, Self::NODE) };
        Self::record("layers dtor".to_string());
    }

    // Frees every node of the list at `head` and links the head to itself.
    fn clear(head: usize) {
        // SAFETY: nodes of the stand-in's own list, each with its mesh data vectors on the stand-in game heap.
        unsafe {
            let mut node = (head as *const usize).read();
            while node != head {
                let next = (node as *const usize).read();
                for vector in [0x20usize, 0x68, 0x80] {
                    let [first, _, end] = ((node + vector) as *const [usize; 3]).read();
                    if first != 0 {
                        HeapProbe::free(first as *mut u8, end - first);
                    }
                }
                HeapProbe::free(node as *mut u8, Self::NODE);
                node = next;
            }
            (head as *mut [usize; 2]).write([head, head]);
        }
    }

    // A box entry and a block region entry, each stored in place (mode 2) and destroyed by `destroy_input`.
    extern "C" fn inputs_make(
        out: *mut [usize; 3],
        bounds: *const [f32; 6],
        transform: *const [f32; 16],
        chunk_source: usize,
    ) -> *mut [usize; 3] {
        // SAFETY: the loader passes live arguments.
        let (bounds, transform) = unsafe { (bounds.read(), transform.read()) };
        Self::record(format!(
            "inputs box={bounds:?} identity={} chunk_source={}",
            transform == [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0],
            chunk_source != 0
        ));
        // SAFETY: blocks of the stand-in game heap, written whole.
        unsafe {
            let entries = HeapProbe::alloc(2 * Self::ENTRY) as usize;
            std::ptr::write_bytes(entries as *mut u8, 0, 2 * Self::ENTRY);
            let region = HeapProbe::alloc(Self::REGION) as usize;
            std::ptr::write_bytes(region as *mut u8, 0, Self::REGION);
            (region as *mut usize).write(std::ptr::from_ref(&REGION_VTABLE).addr());
            let min = [bounds[0] as i32, bounds[1] as i32, bounds[2] as i32];
            let size = [bounds[3] as i32 - min[0], bounds[4] as i32 - min[1], bounds[5] as i32 - min[2]];
            ((region + 0x180) as *mut [i32; 3]).write_unaligned(min);
            ((region + 0x18C) as *mut [i32; 3]).write_unaligned(size);
            for (index, (kind, object)) in [(Self::BOX_TYPE, 0), (Self::REGION_TYPE, region)].into_iter().enumerate() {
                let entry = entries + index * Self::ENTRY;
                (entry as *mut usize).write(object);
                ((entry + 0x18) as *mut usize).write(Self::destroy_input as *const () as usize);
                ((entry + 0x20) as *mut u32).write(kind);
                ((entry + 0x24) as *mut u8).write(2);
            }
            out.write([entries, entries + 2 * Self::ENTRY, entries + 2 * Self::ENTRY]);
        }
        out
    }

    extern "C" fn destroy_input(entry: usize) {
        // SAFETY: an entry `inputs_make` wrote.
        unsafe {
            let object = (entry as *const usize).read();
            if object == 0 {
                Self::record("input destroyed box".to_string());
                return;
            }
            let vtable = (object as *const usize).read();
            let game = vtable == std::ptr::from_ref(&REGION_VTABLE).addr();
            Self::record(format!("input destroyed region vtable={}", if game { "game" } else { "loader" }));
            HeapProbe::free(object as *mut u8, Self::REGION);
        }
    }

    // Reads each position of the box through the region's slots and writes the top face of each pipeline block.
    extern "C" fn bake(map: *mut [usize; 8], _graph: usize, inputs: *const [usize; 3]) {
        // SAFETY: the loader passes the map `layers_ctor` built and the inputs `inputs_make` built.
        unsafe {
            let head = (*map)[1];
            Self::clear(head);
            (*map)[2] = 0;
            let [first, last, _] = inputs.read();
            let region = (first..last)
                .step_by(Self::ENTRY)
                .find(|entry| ((entry + 0x20) as *const u32).read() == Self::REGION_TYPE)
                .map(|entry| (entry as *const usize).read())
                .unwrap();
            let slots = ((region as *const usize).read() as *const [usize; 4]).read();
            type Read = extern "C" fn(usize, *mut [usize; 2], *const [i32; 3]) -> *mut [usize; 2];
            let read = std::mem::transmute::<usize, Read>(slots[1]);
            let extra = std::mem::transmute::<usize, extern "C" fn(usize, *const [i32; 3]) -> usize>(slots[3]);
            let min = ((region + 0x180) as *const [i32; 3]).read_unaligned();
            let size = ((region + 0x18C) as *const [i32; 3]).read_unaligned();
            let mut quads: Vec<[i32; 3]> = Vec::new();
            for x in 0..size[0] {
                for y in 0..size[1] {
                    for z in 0..size[2] {
                        let mut out = [0usize; 2];
                        let local = [x, y, z];
                        read(region, &raw mut out, &raw const local);
                        let [block, light] = out;
                        if ChunkGame::block_word(block, 2) == 1 {
                            let world = [min[0] + x, min[1] + y, min[2] + z];
                            let extra = extra(region, &raw const local);
                            Self::record(format!(
                                "bake block at {},{},{} light={light:#x} extra={}",
                                world[0],
                                world[1],
                                world[2],
                                if extra == ChunkGame::air() { "air" } else { "other" }
                            ));
                            quads.push(local);
                        }
                    }
                }
            }
            if quads.is_empty() {
                return;
            }
            let node = HeapProbe::alloc(Self::NODE) as usize;
            std::ptr::write_bytes(node as *mut u8, 0, Self::NODE);
            (node as *mut [usize; 2]).write([head, head]);
            ((node + 0x10) as *mut u8).write(Self::LAYER);
            ((node + 0x18) as *mut u8).write(2);
            let positions: Vec<[f32; 3]> = quads
                .iter()
                .flat_map(|[x, y, z]| {
                    let [x, y, z] = [*x as f32, *y as f32 + 1.0, *z as f32];
                    [[x, y, z], [x + 1.0, y, z], [x + 1.0, y, z + 1.0], [x, y, z + 1.0]]
                })
                .collect();
            let indices: Vec<u32> =
                (0..quads.len() as u32).flat_map(|quad| [0, 1, 2, 0, 2, 3].map(|corner| quad * 4 + corner)).collect();
            let colors = vec![Self::BAKED_COLOR; positions.len()];
            Self::fill(node + 0x20, &positions);
            Self::fill(node + 0x68, &indices);
            Self::fill(node + 0x80, &colors);
            (head as *mut [usize; 2]).write([node, node]);
            (*map)[2] = 1;
        }
    }

    // Writes `items` into a new vector at `vector` on the stand-in game heap.
    //
    // Safety: `vector` is an empty vector of `T` inside a node.
    unsafe fn fill<T: Copy>(vector: usize, items: &[T]) {
        let bytes = size_of_val(items);
        // SAFETY: the caller's contract; the block holds the items.
        unsafe {
            let block = HeapProbe::alloc(bytes) as usize;
            std::ptr::copy_nonoverlapping(items.as_ptr().cast::<u8>(), block as *mut u8, bytes);
            (vector as *mut [usize; 3]).write([block, block + bytes, block + bytes]);
        }
    }
}
