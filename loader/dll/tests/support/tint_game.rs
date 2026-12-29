use std::hint::black_box;
use std::sync::Mutex;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};

use amml::HashedStringLayout30;
use amml_data::{EntryKind, Resolved};
use amml_msvc::MsvcHeap;

use super::{ChunkGame, ChunkKind, FakeVtable, Harness, HeapProbe, MesherGame, RenderGame};

// The stand-in blocks of the world, by block position.
static WORLD: Mutex<Vec<([i32; 3], ChunkKind)>> = Mutex::new(Vec::new());
// The positions (x and z in the chunk, y in the world) of the other biome; every other position is the lush one.
static OTHER: Mutex<Vec<[i32; 3]>> = Mutex::new(Vec::new());
// What the stand-in `RenderChunkBuilder.build` does.
static PLAN: Mutex<Vec<Step>> = Mutex::new(Vec::new());
// The arguments of each `build` call.
static BUILDS: Mutex<Vec<[u64; 6]>> = Mutex::new(Vec::new());
// The chunk positions `getChunk` was asked for.
static CHUNKS: Mutex<Vec<(i32, i32)>> = Mutex::new(Vec::new());
// The block boxes `_setDirty` was given.
static MARKS: Mutex<Vec<([i32; 3], [i32; 3])>> = Mutex::new(Vec::new());
static COORDINATOR_VTABLE: FakeVtable<1> = FakeVtable([TintGame::unused as *const ()]);
// The colour the stand-in tessellation writes to every vertex.
static VERTEX_COLOR: AtomicU32 = AtomicU32::new(TintGame::COLOR);
// The layers the stand-in build was given for its leaf blocks.
static LAYERS: Mutex<Vec<u8>> = Mutex::new(Vec::new());
// Whether a cube adds an index to the mesh.
static INDICES: AtomicBool = AtomicBool::new(false);
static CUBE_CALLS: AtomicUsize = AtomicUsize::new(0);
static WORLD_CALLS: AtomicUsize = AtomicUsize::new(0);
// The stand-in tessellator the build writes into, the stand-in block tessellator, and the two biomes.
static OBJECTS: OnceLock<Objects> = OnceLock::new();

struct Objects {
    list: usize,
    tessellator: usize,
    lush: usize,
    other: usize,
}

#[repr(C)]
struct Region {
    vtable: &'static FakeVtable<4>,
}

// SAFETY: the static holds a reference to a static table of code addresses.
unsafe impl Sync for Region {}

static REGION_VTABLE: FakeVtable<4> = FakeVtable([
    TintGame::unused as *const (),
    TintGame::unused as *const (),
    TintGame::get_block as *const (),
    TintGame::get_chunk as *const (),
]);
static REGION: Region = Region { vtable: &REGION_VTABLE };

type CubeFn = extern "C" fn(usize, usize, usize, *const [i32; 3], usize) -> u64;
type WorldFn = extern "C" fn(usize, usize, usize, *const [i32; 3], u8) -> u8;
type BuildFn = extern "C" fn(usize, usize, u64, u64, u64, usize);
type LayerFn = extern "C" fn(usize, usize, usize, *const [i32; 3]) -> u64;
type SetDirtyFn = extern "C" fn(usize, *const [i32; 3], *const [i32; 3], bool, bool, bool);

/// One thing the stand-in chunk build does.
#[derive(Clone)]
pub enum Step {
    /// A block through `tessellateOpaqueCube`.
    Cube(ChunkKind, [i32; 3]),
    /// A block through `tessellateInWorld`.
    World(ChunkKind, [i32; 3]),
    /// The render layer of a snowy leaf block at a position, through `LeafBlock.getRenderLayer`.
    Layer([i32; 3]),
    /// A call in the middle of the build, on its thread.
    Call(fn()),
    /// A second build inside this one, on the same thread.
    Nested(Vec<Step>),
}

/// One quad of the stand-in mesh.
#[derive(Debug, Clone, PartialEq)]
pub struct Quad {
    pub positions: [[f32; 3]; 4],
    pub colors: [u32; 4],
    pub texture: [[f32; 2]; 4],
    pub light: [[f32; 2]; 4],
    /// The way the quad faces, as the game notes it beside the mesh: an axis and a side.
    pub face: u32,
}

impl Quad {
    /// Whether the quad has an area: the loader hides a quad it does not use by giving it one point.
    pub fn is_shown(&self) -> bool {
        self.positions.iter().any(|corner| *corner != self.positions[0])
    }
}

/// Stand-ins with the game signatures for the chunk build: `RenderChunkBuilder.build`, the two block tessellation
/// functions, the block source of the build (`getBlock`, `getChunk`) and `LevelChunk::getBiome`, over the stand-ins of
/// `MesherGame`. The block functions append the quads of the block, relative to its chunk section, to the mesh data
/// of the tessellator they are given.
pub struct TintGame;

impl TintGame {
    /// The colour the stand-in tessellation writes to every vertex.
    pub const COLOR: u32 = 0xFF80_8080;
    pub const TEXTURE: [[f32; 2]; 4] = [[0.1, 0.2], [0.3, 0.2], [0.3, 0.4], [0.1, 0.4]];
    pub const LIGHT: [f32; 2] = [0.5, 0.5];
    /// What the cube function gives back.
    pub const CUBE_RESULT: u64 = 0x77;
    pub const LUSH: &'static str = "minecraft:lush_caves";
    /// The arguments of the stand-in build call: builder, chunk, the unread third, fourth, fifth and sixth.
    pub const BUILD_ARGS: [u64; 6] = [0xB1, 0xC2, 0x1111_2222_3333_4444, 0x5555_6666_7777_8888, 0x0101, 0xF6];
    // The byte of a stand-in block that is 1 for a whole opaque cube.
    const CUBE_AT: usize = 0x40;
    // The vertices a vector of the stand-in mesh holds at most.
    const CAPACITY: usize = 4096;
    // `mMeshData.mPositions`, `mColors` and the UV sets in the tessellator.
    const POSITIONS: usize = 0x10;
    const COLORS: usize = 0x70;
    const UV: usize = 0xA0;
    const INDICES: usize = 0x58;
    // The faces of the quads, in the tessellator.
    const FACES: usize = 0x1E8;
    // `mRenderChunkCoordinators` in the renderer; the list head pointer is its first word.
    const COORDINATORS_AT: usize = 0x100;

    /// The entries of the mesher stand-ins with the chunk build stand-ins over them; `without` names entries to leave
    /// out. Places the whole cubes and the tint method of water, and clears the records.
    pub fn entries(without: &[&str]) -> Vec<(&'static str, Resolved)> {
        let mut entries = MesherGame::entries(without);
        for kind in [ChunkKind::Stone, ChunkKind::Dirt] {
            ChunkGame::set_block_word(kind as usize, Self::CUBE_AT / 8, 1);
        }
        MesherGame::set_tint(ChunkKind::Water, 6);
        let function = |address: usize| (EntryKind::Function, address as u64 - Harness::BASE);
        let field = |value: usize| (EntryKind::Field, value as u64);
        let own = [
            ("RenderChunkBuilder.build", function(Self::build as BuildFn as *const () as usize)),
            ("BlockTessellator.tessellateOpaqueCube", function(Self::cube as CubeFn as *const () as usize)),
            ("BlockTessellator.tessellateInWorld", function(Self::in_world as WorldFn as *const () as usize)),
            ("BlockTessellator.mRegion", field(8)),
            ("LeafBlock.getRenderLayer", function(Self::leaf_layer as LayerFn as *const () as usize)),
            ("Block.mIsOpaqueCube", field(Self::CUBE_AT)),
            ("BlockSource.getBlock", function(Self::get_block as *const () as usize)),
            ("LevelChunk.getBiome", function(Self::get_biome as *const () as usize)),
            ("Biome.mId", field(0)),
            ("Biome.mHash", field(8)),
            ("BlockTypeRegistry.lookupByName", function(Self::lookup_by_name as *const () as usize)),
        ];
        for (name, (kind, value)) in own {
            entries.retain(|(held, _)| *held != name);
            if !without.contains(&name) {
                entries.push((name, Resolved { kind, value, recipes_agreeing: 2 }));
            }
        }
        let coordinator = [
            ("LevelRenderer.mRenderChunkCoordinators", field(Self::COORDINATORS_AT)),
            ("RenderChunkCoordinator._setDirty", function(Self::set_dirty as SetDirtyFn as *const () as usize)),
            ("RenderChunkCoordinator.vtable", function(std::ptr::from_ref(&COORDINATOR_VTABLE).addr())),
        ];
        for (name, (kind, value)) in coordinator {
            entries.retain(|(held, _)| *held != name);
            if !without.contains(&name) {
                entries.push((name, Resolved { kind, value, recipes_agreeing: 2 }));
            }
        }
        VERTEX_COLOR.store(Self::COLOR, Ordering::SeqCst);
        MARKS.lock().unwrap().clear();
        WORLD.lock().unwrap().clear();
        OTHER.lock().unwrap().clear();
        BUILDS.lock().unwrap().clear();
        LAYERS.lock().unwrap().clear();
        entries
    }

    /// The colour the stand-in tessellation writes from now on, as the game colours a plant itself.
    pub fn set_vertex_color(color: u32) {
        VERTEX_COLOR.store(color, Ordering::SeqCst);
    }

    /// One game frame with the camera of the renderer at `position`: `renderLevel` of a renderer that holds one render
    /// chunk coordinator.
    pub fn render_frame(position: [f32; 3]) {
        RenderGame::set_camera(Some(position));
        Self::render_with_coordinator();
    }

    /// As `render_frame`, with no view of the frame at the camera of the renderer.
    pub fn render_frame_without_view(position: [f32; 3]) {
        RenderGame::set_views(position, &[]);
        Self::render_with_coordinator();
    }

    /// As `render_frame`, with a renderer that holds no coordinator, so a mark of the frame is refused.
    pub fn render_frame_without_coordinator(position: [f32; 3]) {
        RenderGame::set_camera(Some(position));
        let renderer = RenderGame::renderer();
        // SAFETY: as in `render_with_coordinator`; a null head is an empty map.
        unsafe { std::ptr::with_exposed_provenance_mut::<usize>(renderer + Self::COORDINATORS_AT).write(0) };
        RenderGame::render();
    }

    fn render_with_coordinator() {
        let renderer = RenderGame::renderer();
        let coordinator = Box::leak(Box::new([std::ptr::from_ref(&COORDINATOR_VTABLE).addr(), 0]));
        // A list of one node: the head, and the node with the dimension, the coordinator and its control block.
        let head = Box::leak(Box::new([0usize; 2]));
        let node = Box::leak(Box::new([0usize; 5]));
        let head_at = head.as_mut_ptr().expose_provenance();
        node[0] = head_at;
        node[1] = head_at;
        node[3] = coordinator.as_mut_ptr().expose_provenance();
        head[0] = node.as_mut_ptr().expose_provenance();
        head[1] = head[0];
        // SAFETY: the renderer is a leaked block of 400h bytes; the map's head pointer sits inside it.
        unsafe { std::ptr::with_exposed_provenance_mut::<usize>(renderer + Self::COORDINATORS_AT).write(head_at) };
        RenderGame::render();
    }

    /// The block boxes marked dirty so far.
    pub fn marks() -> Vec<([i32; 3], [i32; 3])> {
        MARKS.lock().unwrap().clone()
    }

    pub fn clear_marks() {
        MARKS.lock().unwrap().clear();
    }

    /// Gives the lush biome another name, as a custom biome of the next world has under the same id.
    pub fn rename_lush(name: &'static str) {
        let biome = Self::objects().lush;
        // SAFETY: `lush` is the leaked stand-in biome: its text pointer, length and capacity are words 2, 4 and 5.
        unsafe {
            let words = biome as *mut u64;
            assert!(name.len() >= 16);
            words.add(2).write(name.as_ptr().addr() as u64);
            words.add(4).write(name.len() as u64);
            words.add(5).write(name.len() as u64);
        }
    }

    extern "C" fn set_dirty(
        _coordinator: usize,
        min: *const [i32; 3],
        max: *const [i32; 3],
        _immediate: bool,
        _visibility: bool,
        _interlock: bool,
    ) {
        // SAFETY: two live positions for the call.
        MARKS.lock().unwrap().push(unsafe { (min.read(), max.read()) });
    }

    /// The game heap the mesher vectors grow on.
    pub fn heap() -> MsvcHeap {
        MsvcHeap::new(Self::alloc, HeapProbe::free)
    }

    extern "C" fn alloc(size: usize) -> *mut u8 {
        // SAFETY: the probe heap takes any size.
        unsafe { HeapProbe::alloc(size) }
    }

    /// The block source of the stand-in build.
    pub fn region() -> usize {
        std::ptr::from_ref(&REGION).addr()
    }

    /// Puts a block of `kind` in the world, for the neighbour reads.
    pub fn place(pos: [i32; 3], kind: ChunkKind) {
        WORLD.lock().unwrap().push((pos, kind));
    }

    /// Gives the block position `pos` the other biome.
    pub fn set_other_biome(pos: [i32; 3]) {
        OTHER.lock().unwrap().push([pos[0] & 15, pos[1], pos[2] & 15]);
    }

    /// Runs one stand-in chunk build of `steps` into an empty mesh, through the address of the build function.
    pub fn run(steps: &[Step]) {
        Self::clear_mesh();
        *PLAN.lock().unwrap() = steps.to_vec();
        Self::call_build();
    }

    /// The arguments of every build call so far.
    pub fn builds() -> Vec<[u64; 6]> {
        BUILDS.lock().unwrap().clone()
    }

    /// Tessellates one cube with no chunk build around it, into an empty mesh; gives the result of the call.
    pub fn cube_alone(kind: ChunkKind, pos: [i32; 3]) -> u64 {
        Self::clear_mesh();
        Self::call_cube(kind, pos)
    }

    /// Asks the layer of a snowy leaf block with no chunk build around it, and records it.
    pub fn layer_alone(pos: [i32; 3]) {
        let function = black_box(Self::leaf_layer as LayerFn);
        let layer = function(0, ChunkGame::block(ChunkKind::Leaves), Self::region(), &raw const pos);
        LAYERS.lock().unwrap().push(layer as u8);
    }

    /// The layers asked for so far.
    pub fn layers() -> Vec<u8> {
        LAYERS.lock().unwrap().clone()
    }

    // Every leaf block is snowy and its sides are seen.
    #[inline(never)]
    extern "C" fn leaf_layer(_type: usize, _block: usize, _region: usize, _pos: *const [i32; 3]) -> u64 {
        black_box(10)
    }

    pub fn cube_calls() -> usize {
        CUBE_CALLS.load(Ordering::SeqCst)
    }

    pub fn world_calls() -> usize {
        WORLD_CALLS.load(Ordering::SeqCst)
    }

    /// Makes the block functions add an index for each block, as a mesh with an index list would.
    pub fn add_indices(on: bool) {
        INDICES.store(on, Ordering::SeqCst);
    }

    /// `mCount` of the stand-in mesh.
    pub fn vertex_count() -> usize {
        // SAFETY: `mCount` of the leaked stand-in mesh.
        unsafe { ((Self::objects().list + 0x298) as *const u32).read() as usize }
    }

    pub fn chunk_calls() -> Vec<(i32, i32)> {
        CHUNKS.lock().unwrap().clone()
    }

    pub fn clear_calls() {
        CUBE_CALLS.store(0, Ordering::SeqCst);
        WORLD_CALLS.store(0, Ordering::SeqCst);
        CHUNKS.lock().unwrap().clear();
    }

    /// The quads of the stand-in mesh.
    pub fn quads() -> Vec<Quad> {
        let list = Self::objects().list;
        let positions: Vec<[f32; 3]> = Self::read(list + Self::POSITIONS);
        let colors: Vec<u32> = Self::read(list + Self::COLORS);
        let texture: Vec<[f32; 2]> = Self::read(list + Self::UV);
        let light: Vec<[f32; 2]> = Self::read(list + Self::UV + 0x18);
        let faces: Vec<[u32; 4]> = Self::read(list + Self::FACES);
        assert_eq!(faces.len() * 4, positions.len(), "each quad has its face");
        (0..positions.len() / 4)
            .map(|quad| {
                let at = |corner: usize| quad * 4 + corner;
                Quad {
                    positions: std::array::from_fn(|corner| positions[at(corner)]),
                    colors: std::array::from_fn(|corner| colors[at(corner)]),
                    texture: std::array::from_fn(|corner| texture[at(corner)]),
                    light: std::array::from_fn(|corner| light[at(corner)]),
                    face: faces[quad][0],
                }
            })
            .collect()
    }

    // The elements of the game vector at `vector`.
    fn read<T: Copy>(vector: usize) -> Vec<T> {
        // SAFETY: `vector` is a vector of `T` of a stand-in mesh: first, last, end.
        unsafe {
            let [first, last, _] = (vector as *const [usize; 3]).read();
            (0..(last - first) / size_of::<T>())
                .map(|index| ((first + index * size_of::<T>()) as *const T).read_unaligned())
                .collect()
        }
    }

    fn objects() -> &'static Objects {
        OBJECTS.get_or_init(|| {
            let leak = |words: usize| Box::leak(vec![0u64; words].into_boxed_slice()).as_mut_ptr() as usize;
            let tessellator = leak(4);
            // SAFETY: the leaked block holds four words; the region lies at 8.
            unsafe { ((tessellator + 8) as *mut usize).write(Self::region()) };
            Objects {
                list: leak(0x60),
                tessellator,
                lush: Self::biome(187, Self::LUSH),
                other: Self::biome(1, "minecraft:plains"),
            }
        })
    }

    // A stand-in biome: the id at 0, then the `HashedString` of its name at 8 (hash, then the text in place or through a
    // pointer, its length and its capacity).
    fn biome(id: u64, name: &'static str) -> usize {
        let mut words = [0u64; 8];
        words[0] = id;
        if name.len() < 16 {
            let mut inline = [0u8; 16];
            inline[..name.len()].copy_from_slice(name.as_bytes());
            words[2] = u64::from_le_bytes(inline[..8].try_into().unwrap());
            words[3] = u64::from_le_bytes(inline[8..].try_into().unwrap());
            words[5] = 15;
        } else {
            words[2] = name.as_ptr().addr() as u64;
            words[5] = name.len() as u64;
        }
        words[4] = name.len() as u64;
        Box::leak(Box::new(words)).as_ptr().addr()
    }

    fn clear_mesh() {
        let list = Self::objects().list;
        for at in [Self::POSITIONS, Self::COLORS, Self::UV, Self::UV + 0x18, Self::INDICES, Self::FACES] {
            // SAFETY: a vector of the leaked stand-in mesh: first, last, end.
            unsafe {
                let words = (list + at) as *mut [usize; 3];
                let [first, _, end] = words.read();
                words.write([first, first, end]);
            }
        }
        // SAFETY: `mCount` of the leaked stand-in mesh.
        unsafe { ((list + 0x298) as *mut u32).write(0) };
    }

    // Appends `items` to the game vector at `vector`, on a block of a fixed capacity made at the first append.
    fn push<T: Copy>(vector: usize, items: &[T]) {
        let size = size_of::<T>();
        // SAFETY: `vector` is a vector of `T` of a stand-in mesh; its block, when there is one, holds `CAPACITY`
        // elements or more, which no test passes.
        unsafe {
            let words = vector as *mut [usize; 3];
            let [mut first, mut last, mut end] = words.read();
            if first == 0 {
                first = HeapProbe::alloc(Self::CAPACITY * size) as usize;
                last = first;
                end = first + Self::CAPACITY * size;
            }
            assert!(last + size_of_val(items) <= end);
            for item in items {
                (last as *mut T).write_unaligned(*item);
                last += size;
            }
            words.write([first, last, end]);
        }
    }

    /// The way a quad faces: twice the axis all its corners share, and 1 for the high side of the block; 6 for none.
    pub fn facing(corners: &[[f32; 3]; 4]) -> u32 {
        let flat = |axis: &usize| corners.iter().all(|corner| (corner[*axis] - corners[0][*axis]).abs() < 1e-6);
        (0..3).find(flat).map_or(6, |axis| {
            // The turn of the corners tells the two sides of a block apart.
            let [b, c] =
                [1, 2].map(|at| -> [f32; 3] { std::array::from_fn(|side| corners[at][side] - corners[0][side]) });
            let (next, last) = ((axis + 1) % 3, (axis + 2) % 3);
            axis as u32 * 2 + u32::from(b[next] * c[last] - b[last] * c[next] > 0.0)
        })
    }

    fn quad(list: usize, corners: [[f32; 3]; 4]) {
        Self::push(list + Self::POSITIONS, &corners);
        Self::push(list + Self::FACES, &[[Self::facing(&corners), 0, 0, 0]]);
        Self::push(list + Self::COLORS, &[VERTEX_COLOR.load(Ordering::SeqCst); 4]);
        Self::push(list + Self::UV, &Self::TEXTURE);
        Self::push(list + Self::UV + 0x18, &[Self::LIGHT; 4]);
        // SAFETY: `mCount` of a stand-in mesh.
        unsafe {
            let count = (list + 0x298) as *mut u32;
            count.write(count.read() + 4);
        }
    }

    // The six sides of the box from the block corner to `height`, relative to the chunk section.
    fn sides(pos: [i32; 3], height: f32) -> [[[f32; 3]; 4]; 6] {
        let [x, y, z] = pos.map(|axis| (axis & 15) as f32);
        let at = |dx: f32, dy: f32, dz: f32| [x + dx, y + dy * height, z + dz];
        [
            [at(0.0, 1.0, 0.0), at(0.0, 1.0, 1.0), at(1.0, 1.0, 1.0), at(1.0, 1.0, 0.0)],
            [at(0.0, 0.0, 0.0), at(1.0, 0.0, 0.0), at(1.0, 0.0, 1.0), at(0.0, 0.0, 1.0)],
            [at(0.0, 0.0, 0.0), at(0.0, 1.0, 0.0), at(1.0, 1.0, 0.0), at(1.0, 0.0, 0.0)],
            [at(0.0, 0.0, 1.0), at(1.0, 0.0, 1.0), at(1.0, 1.0, 1.0), at(0.0, 1.0, 1.0)],
            [at(0.0, 0.0, 0.0), at(0.0, 0.0, 1.0), at(0.0, 1.0, 1.0), at(0.0, 1.0, 0.0)],
            [at(1.0, 0.0, 0.0), at(1.0, 1.0, 0.0), at(1.0, 1.0, 1.0), at(1.0, 0.0, 1.0)],
        ]
    }

    fn kind_of(block: usize) -> ChunkKind {
        [ChunkKind::Stone, ChunkKind::Water, ChunkKind::Dirt, ChunkKind::Flower, ChunkKind::Slab, ChunkKind::Leaves]
            .into_iter()
            .find(|kind| ChunkGame::block(*kind) == block)
            .unwrap_or(ChunkKind::Stone)
    }

    fn call_build() {
        let [builder, chunk, third, fourth, fifth, sixth] = Self::BUILD_ARGS;
        let function = black_box(Self::build as BuildFn);
        function(
            black_box(builder as usize),
            black_box(chunk as usize),
            third,
            fourth,
            fifth,
            black_box(sixth as usize),
        );
    }

    fn call_cube(kind: ChunkKind, pos: [i32; 3]) -> u64 {
        let objects = Self::objects();
        let function = black_box(Self::cube as CubeFn);
        function(black_box(objects.tessellator), black_box(objects.list), ChunkGame::block(kind), &raw const pos, 0xB0F)
    }

    fn call_world(kind: ChunkKind, pos: [i32; 3]) {
        let objects = Self::objects();
        let function = black_box(Self::in_world as WorldFn);
        function(black_box(objects.tessellator), black_box(objects.list), ChunkGame::block(kind), &raw const pos, 1);
    }

    #[inline(never)]
    extern "C" fn build(builder: usize, chunk: usize, third: u64, fourth: u64, fifth: u64, sixth: usize) {
        BUILDS.lock().unwrap().push([builder as u64, chunk as u64, third, fourth, fifth, sixth as u64]);
        let steps = std::mem::take(&mut *PLAN.lock().unwrap());
        for step in steps {
            match step {
                Step::Cube(kind, pos) => {
                    Self::call_cube(kind, pos);
                }
                Step::World(kind, pos) => Self::call_world(kind, pos),
                Step::Layer(pos) => Self::layer_alone(pos),
                Step::Call(call) => call(),
                Step::Nested(inner) => {
                    *PLAN.lock().unwrap() = inner;
                    Self::call_build();
                }
            }
        }
    }

    #[inline(never)]
    extern "C" fn cube(_this: usize, list: usize, _block: usize, pos: *const [i32; 3], _buffer: usize) -> u64 {
        CUBE_CALLS.fetch_add(1, Ordering::SeqCst);
        // SAFETY: a live position.
        let pos = unsafe { pos.read() };
        for side in Self::sides(pos, 1.0) {
            Self::quad(list, side);
        }
        if INDICES.load(Ordering::SeqCst) {
            Self::push(list + Self::INDICES, &[0u32]);
        }
        black_box(Self::CUBE_RESULT)
    }

    // A plant is two crossed quads, a slab a half box, water a box lower than a block, any other block a whole box.
    #[inline(never)]
    extern "C" fn in_world(_this: usize, list: usize, block: usize, pos: *const [i32; 3], _cached: u8) -> u8 {
        WORLD_CALLS.fetch_add(1, Ordering::SeqCst);
        // SAFETY: a live position.
        let pos = unsafe { pos.read() };
        let height = match Self::kind_of(block) {
            ChunkKind::Flower => {
                let [x, y, z] = pos.map(|axis| (axis & 15) as f32);
                Self::quad(list, [[x, y, z], [x + 1.0, y, z + 1.0], [x + 1.0, y + 1.0, z + 1.0], [x, y + 1.0, z]]);
                Self::quad(list, [[x + 1.0, y, z], [x, y, z + 1.0], [x, y + 1.0, z + 1.0], [x + 1.0, y + 1.0, z]]);
                return 1;
            }
            ChunkKind::Slab => 0.5,
            ChunkKind::Water => 0.889,
            _ => 1.0,
        };
        for side in Self::sides(pos, height) {
            Self::quad(list, side);
        }
        black_box(1)
    }

    extern "C" fn unused() -> usize {
        0
    }

    extern "C" fn get_block(_source: usize, pos: *const [i32; 3]) -> usize {
        // SAFETY: a live position.
        let pos = unsafe { pos.read() };
        WORLD
            .lock()
            .unwrap()
            .iter()
            .find(|(at, _)| *at == pos)
            .map_or_else(ChunkGame::air, |(_, kind)| ChunkGame::block(*kind))
    }

    // Every chunk position gives the one stand-in chunk.
    extern "C" fn get_chunk(_source: usize, x: i32, z: i32) -> usize {
        CHUNKS.lock().unwrap().push((x, z));
        ChunkGame::chunk()
    }

    extern "C" fn get_biome(_chunk: usize, pos: *const [u8; 4]) -> usize {
        // SAFETY: a live `ChunkBlockPos`: x, z, then y as an i16.
        let bytes = unsafe { pos.read() };
        let y = i32::from(i16::from_le_bytes([bytes[2], bytes[3]])) + ChunkGame::MIN_Y;
        let at = [i32::from(bytes[0]), y, i32::from(bytes[1])];
        let objects = Self::objects();
        if OTHER.lock().unwrap().contains(&at) { objects.other } else { objects.lush }
    }

    // `_lookupByNameImpl`: air, and the stand-in stone as `minecraft:white_concrete`.
    extern "C" fn lookup_by_name(
        _registry: usize,
        out: *mut [usize; 2],
        name: *const HashedStringLayout30,
        _data: i32,
        _resolve: i32,
        _log: u8,
    ) -> *mut [usize; 2] {
        // SAFETY: the loader passes a live HashedString of the 30h layout.
        let name = unsafe { &*name };
        let found = match name.text.as_bytes() {
            b"minecraft:air" => [ChunkGame::block_type(ChunkKind::Stone), ChunkGame::air()],
            b"minecraft:white_concrete" => {
                [ChunkGame::block_type(ChunkKind::Stone), ChunkGame::block(ChunkKind::Stone)]
            }
            _ => [0, 0],
        };
        // SAFETY: `out` is the loader's 16-byte result.
        unsafe { out.write(found) };
        out
    }
}
