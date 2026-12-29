use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError, RwLock};
use std::time::Instant;

use amml_abi::AmmlStatus;
use amml_data::{AdapterCatalog, Availability, EntryId, NeedKind};
use amml_runtime::{
    BiomeMatchBook, BiomeTint, BlockFace, RebuildQueue, TintLeafBook, TintLines, TintPainter, TintRange, TintSeason,
    TintStripBook,
};

use super::mesh_columns::MeshColumns;
use super::tint_rebuild::TintRebuild;
use crate::{
    ActorAdapter, BiomeTintDetours, BlockMesher, BlockReadAdapter, Boundary, CameraAdapter, ChunkAdapter,
    ClientAdapter, CoordinatorWalk, LoaderState, NameReader, ObjectRead, OptionsAdapter, RenderCall,
    RenderLevelDetours, SessionAdapter, TessellatorLayout, TintCost, TintSection, ViewCameraReader, WorldAdapter,
    WorldRenderAdapter,
};

static ADAPTER: OnceLock<BiomeTintAdapter> = OnceLock::new();

// The vertices a block added, up to `last`, and for each of its quads the edges that get a line (bit `side`).
type Painted = (usize, [u8; BiomeTintAdapter::MAX_QUADS]);

/// The `render.biome_tint` area: while the game builds a chunk section, the blocks of one biome get its tint, and
/// lines on the faces of whole opaque cubes and of leaves. A leaf face that looks into leaves or a whole cube has none.
/// Leaves count as whole blocks for the lines of a leaf face only; for a cube face only a whole opaque cube does.
///
/// A block the game colours itself in its vertices (a tint method other than none and water) takes the tint at the
/// brightness of those colours; every other block is multiplied by the tint. Leaves are told by the name of their block
/// type, read once for each type (`TintLeafBook`).
///
/// The chunk build threads run this. The tint and the line texture are read once when a section opens (`section`); a
/// block reads no lock and allocates nothing, except the first time a biome id is met after a change of the tint and
/// the first time a block type is met in a world, when its name is read. A block reads the biome of its chunk column;
/// a painted whole cube or leaf block reads its neighbours through the block source of the build.
///
/// A line is a strip along the edge of a face. A strip that goes on from the one of a block built before it makes that
/// one longer. The others are the quads of the game's own block, drawn once more: as many quads as there are strips
/// become the strips, and the rest is cut off. The game grows its own vectors that way.
///
/// Water (tint method 6) is left as it is.
///
/// Snowy leaves of the biome are built in the layer of leaves without snow (the hook on the leaf render layer), so they
/// take the tint and the lines. Without that hook they stay as the game draws them: a leaf with a season lookup for
/// its vertex colour is not painted.
///
/// Only the chunk columns near the camera get lines (`TintRange`): when the camera has gone some chunks, the columns that
/// came into the range are built again. Those that left it keep their lines until the game builds them again.
///
/// A change of the tint builds the world again: after each `renderLevel` of a joined world (`render_level`) the line
/// texture is read, then one batch of chunk columns around the camera and the player is marked through the render
/// chunk coordinators. A world leave drops the queue, the line texture and what was learned of the biomes, and keeps the
/// tint. A render device reset drops the last two, and starts an unfinished rebuild again.
pub struct BiomeTintAdapter {
    state: &'static LoaderState,
    walk: CoordinatorWalk,
    camera: ViewCameraReader,
    rebuild: Mutex<TintRebuild>,
    // Set with each new tint until a block is painted.
    first_block: AtomicBool,
    // Set with each new tint until the line texture is read, or is found to be missing.
    first_solid_read: AtomicBool,
    chunks: &'static ChunkAdapter,
    reads: &'static BlockReadAdapter,
    names: NameReader,
    region_at: usize,
    cube_at: usize,
    block_type_at: usize,
    tint_method_at: usize,
    biome_id_at: usize,
    biome_hash_at: usize,
    full_name_at: usize,
    book: BiomeMatchBook,
    leaves: TintLeafBook,
    // The mod that holds the tint, and the tint.
    held: RwLock<Option<(usize, Arc<BiomeTint>)>>,
    // The bits of the line texture position, u in the high half; `NO_TEXTURE` before the first read.
    solid_uv: AtomicU64,
    solid_changed: AtomicBool,
    // Where the lines go; it follows the camera while a tint is set.
    range: RwLock<TintRange>,
    frames: AtomicU32,
    cost: TintCost,
}

impl BiomeTintAdapter {
    pub const AREA: &'static str = "render.biome_tint";
    const VERSION: u32 = 1;
    const PRIORITY: i32 = i32::MAX;
    /// The frames between two reads of the line texture: about a second.
    pub const SOLID_FRAMES: u32 = 60;
    // The most quads of one block that lines are looked for on; a whole cube has six, a grass block a few more.
    const MAX_QUADS: usize = 32;
    const QUAD: usize = 4;
    // Both light coordinates of a line, so it is bright in the dark.
    const LINE_LIGHT: [f32; 2] = [0.97, 0.97];
    const NO_TEXTURE: u64 = u64::MAX;
    // The view distance in chunks when the game's cannot be read.
    const VIEW_DISTANCE: u32 = 32;

    /// Offers `render.biome_tint` when its catalog shape resolved, the chunk adapter reads biomes, the block read
    /// adapter is installed and the three hooks and the `renderLevel` detour took; logs one `area adapter` or
    /// `area not available` line. Works once per process. Install after `WorldAdapter` and `BlockReadAdapter`.
    pub fn install(state: &'static LoaderState) -> Vec<Availability> {
        let resolved = |name: &str| state.table().get(&EntryId(name.to_string())).is_some();
        let mut rows: Vec<Availability> = AdapterCatalog::availability(&resolved)
            .into_iter()
            .filter(|row| row.kind == NeedKind::Area && row.id == Self::AREA)
            .collect();
        for row in &mut rows {
            if row.shape.is_none() {
                curia::info!("area not available", { area: row.id, missing: row.missing.join(", ") });
                continue;
            }
            if let Err(missing) = Self::start(state) {
                row.shape = None;
                row.missing = vec![missing];
                curia::info!("area not available", { area: row.id, missing: missing });
                continue;
            }
            state.areas().offer(Self::AREA, Self::VERSION);
            curia::info!("area adapter", { area: Self::AREA, shape: "default" });
        }
        rows
    }

    // Makes the adapter and hooks the game; the build is hooked last, as it is what opens a section.
    fn start(state: &'static LoaderState) -> Result<(), &'static str> {
        let adapter = Self::new(state)?;
        ADAPTER.set(adapter).map_err(|_| "a second install")?;
        let hooks = [BiomeTintDetours::cube_hook(), BiomeTintDetours::world_hook(), BiomeTintDetours::build_hook()];
        // Optional, and ahead of the build hook: without it the tint works and snowy leaves keep their snow.
        let leaves = BiomeTintDetours::layer_hook();
        if state.resolve(leaves.entry).is_err() || !leaves.install(state, Self::PRIORITY) {
            curia::info!("biome tint leaves snow stays", { entry: leaves.entry });
        }
        if RenderLevelDetours::install(state) && hooks.iter().all(|hook| hook.install(state, Self::PRIORITY)) {
            Ok(())
        } else {
            Err("a hook")
        }
    }

    fn new(state: &'static LoaderState) -> Result<Self, &'static str> {
        let value =
            |name: &'static str| state.resolve(name).ok().and_then(|value| usize::try_from(value).ok()).ok_or(name);
        let chunks = WorldAdapter::get()
            .and_then(WorldAdapter::chunks)
            .filter(|chunks| chunks.reads_biomes())
            .ok_or("chunk adapter, biome reads")?;
        let layout = state.resolve("HashedString.layout").map_err(|_| "HashedString.layout")?;
        Ok(Self {
            state,
            walk: CoordinatorWalk::new(state).ok_or("coordinator walk")?,
            camera: ViewCameraReader::new(state).ok_or("view camera reader")?,
            rebuild: Mutex::new(TintRebuild::default()),
            first_block: AtomicBool::new(false),
            first_solid_read: AtomicBool::new(false),
            chunks,
            reads: BlockReadAdapter::get().ok_or("block read adapter")?,
            names: NameReader::new(layout).ok_or("HashedString.layout")?,
            region_at: value("BlockTessellator.mRegion")?,
            cube_at: value("Block.mIsOpaqueCube")?,
            block_type_at: value("Block.mBlockType")?,
            tint_method_at: value("BlockType.mTintMethod")?,
            biome_id_at: value("Biome.mId")?,
            biome_hash_at: value("Biome.mHash")?,
            full_name_at: value("BlockType.mNameInfo.mFullName")?,
            book: BiomeMatchBook::new(),
            leaves: TintLeafBook::new(),
            held: RwLock::new(None),
            solid_uv: AtomicU64::new(Self::NO_TEXTURE),
            solid_changed: AtomicBool::new(false),
            range: RwLock::new(TintRange::default()),
            frames: AtomicU32::new(0),
            cost: TintCost::from_env(),
        })
    }

    /// The installed adapter; `None` before `install` or for a missing part. With a hook refused it is there although
    /// the area is not offered, and `set` refuses.
    pub(crate) fn get() -> Option<&'static BiomeTintAdapter> {
        ADAPTER.get()
    }

    /// Runs `body` on the installed adapter; `fallback` before `install`.
    pub fn with<R>(fallback: R, body: impl FnOnce(&BiomeTintAdapter) -> R) -> R {
        match ADAPTER.get() {
            Some(adapter) => body(adapter),
            None => fallback,
        }
    }

    /// Sets (or with `None` clears) the tint of the mod at `owner`, for the chunk builds that start from now on, and
    /// asks for the world to be built again; the same tint again changes nothing, and so does a clear by a mod that
    /// does not hold the tint. `REFUSED` for a tint while another mod holds one, `NOT_AVAILABLE` when the area is not
    /// offered. On the game thread.
    pub fn set(&self, owner: usize, tint: Option<BiomeTint>) -> Result<(), AmmlStatus> {
        if !self.state.areas().is_available(Self::AREA, Self::VERSION) {
            return Err(AmmlStatus::NOT_AVAILABLE);
        }
        // The game is asked before the lock, which the chunk build threads wait for.
        let radius = tint.is_some().then(Self::view_radius);
        let mut held = self.held.write().unwrap_or_else(PoisonError::into_inner);
        if held.as_ref().is_some_and(|(holder, _)| *holder != owner) {
            return if tint.is_none() { Ok(()) } else { Err(AmmlStatus::REFUSED) };
        }
        if held.as_ref().map(|(_, tint)| tint.as_ref()) == tint.as_ref() {
            return Ok(());
        }
        *held = tint.map(|tint| (owner, Arc::new(tint)));
        // Under the lock, so a section takes the generation that belongs to the tint it takes.
        self.book.reset();
        BiomeTintDetours::set_tinted(held.is_some());
        // The next frame reads the line texture before it marks the first chunks.
        self.frames.store(0, Ordering::Relaxed);
        self.first_block.store(held.is_some(), Ordering::Relaxed);
        self.first_solid_read.store(held.is_some(), Ordering::Relaxed);
        {
            let mut rebuild = self.rebuild();
            rebuild.request();
            RenderLevelDetours::set(RenderLevelDetours::BIOME_TINT, true);
        }
        match held.as_ref().zip(radius) {
            Some(((_, tint), radius)) => {
                let lines = if tint.lines == TintLines::Grid { "grid" } else { "flat" };
                let side = 2 * radius + 1;
                curia::info!("biome tint set", { biome: tint.biome.as_str(), lines: lines, columns: side * side });
            }
            None => curia::info!("biome tint cleared"),
        }
        Ok(())
    }

    /// The mod at `owner` is disabled: its tint goes, and the world is built again without it.
    pub(crate) fn clear_owner(&self, owner: usize) {
        // A clear is refused only when the area is not offered, and then no mod holds a tint.
        let _ = self.set(owner, None);
    }

    /// The world is left: what belongs to it goes (the queued columns, the learned biome and leaf answers, as biome
    /// ids and block types can differ in the next world, and the line texture position). The tint stays.
    pub(crate) fn drop_world(&self) {
        self.forget_world_reads();
        *self.range.write().unwrap_or_else(PoisonError::into_inner) = TintRange::default();
        self.rebuild().clear();
    }

    /// The render device was reset: the learned biome and leaf answers and the line texture position go. The world
    /// stays joined, so a rebuild that was asked for or is running starts again.
    pub fn device_reset(&self) {
        self.forget_world_reads();
        let mut rebuild = self.rebuild();
        if rebuild.is_busy() {
            rebuild.request();
        }
    }

    // Forgets what was read from the world: the biome and leaf answers and the line texture position.
    fn forget_world_reads(&self) {
        let _held = self.held.write().unwrap_or_else(PoisonError::into_inner);
        // Under the lock, as in `set`.
        self.book.reset();
        self.leaves.reset();
        self.solid_uv.store(Self::NO_TEXTURE, Ordering::Relaxed);
        self.solid_changed.store(false, Ordering::Relaxed);
        self.frames.store(0, Ordering::Relaxed);
    }

    /// After the game's `renderLevel` of `call`, on its thread, while a world is joined: reads the line texture while a
    /// tint is set, starts the rebuild that was asked for (again, when the texture changed) and marks one batch.
    pub(crate) fn render_level(&self, call: RenderCall) {
        let gate = self.state.events().gate();
        if !gate.is_open() || gate.epoch().0 == 0 {
            return;
        }
        // The texture comes first, so that the chunks of the first batch are built with lines.
        if BiomeTintDetours::is_tinted() {
            self.solid_frame(|| WorldRenderAdapter::with(None, |adapter| adapter.solid_uv(call.screen)));
            if self.solid_changed() {
                self.rebuild().request();
            }
        }
        let requested = self.rebuild().is_requested();
        // The game is asked before the locks.
        let camera = if requested || BiomeTintDetours::is_tinted() { self.camera_chunk(call) } else { None };
        let asked = requested.then(|| (camera, Self::player_chunk(), Self::view_radius()));
        if let Some(camera) = camera {
            let mut range = self.range.write().unwrap_or_else(PoisonError::into_inner);
            // The range moves before the columns are marked, so their builds see where it is.
            if requested {
                range.set(camera);
            } else if let Some(from) = range.follow(camera) {
                self.rebuild().follow(from, camera, TintRange::RADIUS);
            }
        }
        let (boxes, done) = {
            let mut rebuild = self.rebuild();
            if let Some((camera, player, radius)) = asked
                && let Some((center, second)) = rebuild.centers(camera, player)
            {
                rebuild.start(center, second, radius);
            }
            // A request that waits for the camera leaves the old columns to go on.
            rebuild.take()
        };
        if !boxes.is_empty() {
            self.mark(call.renderer, &boxes, done);
        }
        let rebuild = self.rebuild();
        RenderLevelDetours::set(RenderLevelDetours::BIOME_TINT, BiomeTintDetours::is_tinted() || rebuild.is_busy());
    }

    // Marks the batch `boxes` for a rebuild; `done` is the frames of the whole rebuild with the last batch.
    fn mark(&self, renderer: usize, boxes: &[([i32; 3], [i32; 3])], done: Option<u32>) {
        // SAFETY: `renderer` is the level renderer of the running `renderLevel` call, on the thread of its update.
        match unsafe { self.walk.mark(std::ptr::with_exposed_provenance_mut(renderer), boxes) } {
            Ok(_) => {
                if let Some(frames) = done {
                    curia::info!("biome tint rebuild done", { frames: frames });
                }
            }
            Err(reason) => {
                if !self.rebuild().ask_again() {
                    curia::warn!("biome tint rebuild refused", { reason: reason });
                }
            }
        }
    }

    // The chunk (x, z) of the camera of the running frame; `None` when no view of the frame is at it.
    fn camera_chunk(&self, call: RenderCall) -> Option<[i32; 2]> {
        // SAFETY: the arguments of the running `renderLevel` call, on its thread.
        let position = unsafe { self.camera.read(call) }.or_else(|| {
            // While a mod sets the camera pose, the view is at the pose.
            let written = CameraAdapter::with([None; 2], CameraAdapter::written_positions);
            // SAFETY: as above.
            written.into_iter().flatten().find_map(|wanted| unsafe { self.camera.read_at(call, wanted) })
        })?;
        Some(Self::chunk_of(position[0], position[2]))
    }

    // The chunk (x, z) of the local player of the primary client; `None` without one. On the game thread.
    fn player_chunk() -> Option<[i32; 2]> {
        let client = std::ptr::with_exposed_provenance(SessionAdapter::primary_client()?);
        let player = ClientAdapter::get()?.local_player(client).ok().filter(|player| *player != 0)?;
        let position = ActorAdapter::get()?.position(std::ptr::with_exposed_provenance(player)).ok()?;
        Some(Self::chunk_of(position.x, position.z))
    }

    // The chunk that holds the block position `x`, `z`.
    fn chunk_of(x: f32, z: f32) -> [i32; 2] {
        [x, z].map(|axis| (axis.floor() as i32) >> 4)
    }

    // The view distance of the primary client in chunks, as far as a rebuild goes.
    fn view_radius() -> u32 {
        OptionsAdapter::get()
            .zip(SessionAdapter::primary_client())
            .and_then(|(options, client)| options.view_distance_chunks(std::ptr::with_exposed_provenance(client)).ok())
            .unwrap_or(Self::VIEW_DISTANCE)
            .min(RebuildQueue::MAX_RADIUS)
    }

    // A poisoned lock is recovered: the queue is plain data.
    fn rebuild(&self) -> MutexGuard<'_, TintRebuild> {
        self.rebuild.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Once per frame, on the render thread: every `SOLID_FRAMES` frames, from the first, takes the line texture
    /// position from `read` (`BlockMesher::solid_uv`). A read that gives nothing keeps the last one; when it is the first
    /// of a new tint, it logs that the lines are not available.
    pub fn solid_frame(&self, read: impl FnOnce() -> Option<[f32; 2]>) {
        if !self.frames.fetch_add(1, Ordering::Relaxed).is_multiple_of(Self::SOLID_FRAMES) {
            return;
        }
        let solid = read();
        let first = self.first_solid_read.swap(false, Ordering::Relaxed);
        let Some([u, v]) = solid else {
            if first {
                curia::warn!("biome tint lines not available", { area: Self::AREA });
            }
            return;
        };
        let bits = u64::from(u.to_bits()) << 32 | u64::from(v.to_bits());
        if self.solid_uv.swap(bits, Ordering::Relaxed) != bits {
            self.solid_changed.store(true, Ordering::Relaxed);
        }
    }

    /// Whether the line texture position changed since the last question; the first one read is a change.
    pub fn solid_changed(&self) -> bool {
        self.solid_changed.swap(false, Ordering::Relaxed)
    }

    /// A section for a chunk build that starts now; `None` without a tint.
    pub(crate) fn section(&self) -> Option<TintSection> {
        let held = self.held.read().unwrap_or_else(PoisonError::into_inner);
        let generation = self.book.begin();
        let (_, tint) = held.as_ref()?;
        let bits = self.solid_uv.load(Ordering::Relaxed);
        let solid = (bits != Self::NO_TEXTURE).then(|| [(bits >> 32) as u32, bits as u32].map(f32::from_bits));
        let range = *self.range.read().unwrap_or_else(PoisonError::into_inner);
        Some(TintSection::new(Arc::clone(tint), generation, solid, range))
    }

    /// A section ended.
    pub(crate) fn section_closed(&self) {
        self.cost.log_due(Instant::now());
    }

    /// Draws a block with `call`, the game's own function, and paints it when it is of the biome of the section. Gives
    /// what the first call gave.
    ///
    /// # Safety
    /// `tessellator`, `list`, `block` and `pos` are those the game gave the block function of `call`, on the thread of
    /// the chunk build that `section` belongs to; `list`, `pos` and `tessellator` are not null.
    pub(crate) unsafe fn paint(
        &self,
        section: &mut TintSection,
        tessellator: usize,
        list: *mut TessellatorLayout,
        block: usize,
        pos: *const [i32; 3],
        call: impl Fn() -> u64,
    ) -> u64 {
        let started = self.cost.start_block();
        // SAFETY: the game gave a live position for the call; it is read before the game's function runs.
        let at = unsafe { pos.read() };
        // SAFETY: the game's live tessellator.
        let first = unsafe { (*list).mesh_data.positions.len() };
        let result = call();
        let timed = started.map(|started| (started.elapsed(), Instant::now()));
        // SAFETY: the function's contract; `first` vertices were there before the block.
        let painted = Boundary::run(None, || unsafe { self.tint(section, tessellator, list, block, at, first) });
        if let Some((last, edges)) = &painted {
            self.cost.note_lines(edges);
            // SAFETY: as above; the block's quads are the vertices from `first` up to `last`.
            let quads = unsafe { Self::lines(section, list, at, (first, *last), edges, &call) };
            self.cost.note_quads(quads);
        }
        if let Some((game, after)) = timed {
            self.cost.note_timed(game, after.elapsed(), painted.is_some());
        }
        result
    }

    // Tints the vertices the block added from `first` on, when it is of the biome and not water, and finds the edges
    // of its quads that get a line. `None` when nothing was painted. The mesh changes only at the end, so a panic on
    // the way leaves it as the game made it.
    //
    // Safety: as `paint`.
    unsafe fn tint(
        &self,
        section: &mut TintSection,
        tessellator: usize,
        list: *mut TessellatorLayout,
        block: usize,
        pos: [i32; 3],
        first: usize,
    ) -> Option<Painted> {
        // SAFETY: the game's live tessellator; the game calls made while the borrow lives read the world and do not
        // touch the tessellator.
        let data = unsafe { &mut (*list).mesh_data };
        let last = data.positions.len();
        if last <= first {
            return None;
        }
        // SAFETY: a live block tessellator holds its block source at `mRegion`.
        let region = unsafe { ObjectRead::pointer(tessellator, self.region_at) }.filter(|region| *region != 0)?;
        // SAFETY: the block source of this build, on its thread.
        let biome = unsafe { section.biome(self.chunks, region, pos) };
        // SAFETY: the chunk of the build gave a live biome, or null.
        if !unsafe { self.matches(section, biome) } {
            return None;
        }
        // SAFETY: a live block holds its block type pointer, and a live block type its tint method byte.
        let method = unsafe {
            ObjectRead::pointer(block, self.block_type_at)
                .and_then(|block_type| ObjectRead::value::<u8>(block_type, self.tint_method_at))
        };
        if method == Some(TintPainter::WATER) {
            return None;
        }
        self.cost.note_hit();
        if self.first_block.load(Ordering::Relaxed) && self.first_block.swap(false, Ordering::Relaxed) {
            curia::info!("biome tint first block");
        }
        if data.colors.len() != last {
            return None;
        }
        let mut edges = [0u8; Self::MAX_QUADS];
        let added = last - first;
        // SAFETY: a live block.
        let cube = unsafe { self.is_cube(block) };
        // SAFETY: as above.
        let leaf = !cube && unsafe { self.is_leaf(block) };
        if leaf
            && BlockMesher::slice(&mut data.colors).get(first).is_some_and(|color| TintSeason::is_season_color(*color))
        {
            return None;
        }
        if (cube || leaf)
            && section.has_lines(pos)
            && added.is_multiple_of(Self::QUAD)
            && added / Self::QUAD <= Self::MAX_QUADS
            && data.texture_uvs[0].len() == last
        {
            let (quads, _) = data.positions.as_slice()[first..].as_chunks::<4>();
            for (quad, edge) in quads.iter().zip(&mut edges) {
                let Some(face) = BlockFace::of(quad, pos) else { continue };
                // SAFETY: the block source of this build, on its thread.
                if leaf && unsafe { self.is_whole_at(region, face.front(), leaf) } {
                    continue;
                }
                for side in 0..Self::QUAD {
                    // SAFETY: the block source of this build, on its thread.
                    if unsafe { self.has_line(section, region, &face, side, leaf) } {
                        *edge |= 1 << side;
                    }
                }
            }
        }
        let tint = section.tint().color;
        let paint =
            if method.is_some_and(TintPainter::colors_itself) { TintPainter::recolor } else { TintPainter::multiply };
        for color in &mut BlockMesher::slice(&mut data.colors)[first..] {
            *color = paint(*color, tint);
        }
        Some((last, edges))
    }

    /// Whether the block at `pos` is in the biome of the tint of `section`.
    ///
    /// # Safety
    /// `region` is the live block source of the running build that `section` belongs to, on its thread.
    pub(crate) unsafe fn is_tinted_at(&self, section: &mut TintSection, region: usize, pos: [i32; 3]) -> bool {
        // SAFETY: the function's contract.
        let biome = unsafe { section.biome(self.chunks, region, pos) };
        // SAFETY: the chunk of the build gave a live biome, or null.
        unsafe { self.matches(section, biome) }
    }

    // Whether `biome` is the biome of the tint of `section`; 0 is none.
    //
    // Safety: `biome` is a live game `Biome` or 0.
    unsafe fn matches(&self, section: &TintSection, biome: usize) -> bool {
        if biome == 0 {
            return false;
        }
        // SAFETY: a live biome holds its two-byte id at `mId`.
        let Some(id) = (unsafe { ObjectRead::value::<u16>(biome, self.biome_id_at) }) else { return false };
        if let Some(known) = self.book.get(section.generation(), id) {
            return known;
        }
        // SAFETY: a live biome holds the `HashedString` of its name at `mHash`.
        let name = unsafe { self.names.read(biome + self.biome_hash_at) };
        let matches = name.as_deref() == Some(section.tint().biome.as_str());
        self.book.learn(section.generation(), id, matches);
        matches
    }

    // Whether the block at `block` is a whole opaque cube.
    //
    // Safety: `block` is a live game block or 0.
    unsafe fn is_cube(&self, block: usize) -> bool {
        // SAFETY: a live block holds its one-byte cube flag at the entry's offset.
        unsafe { ObjectRead::value::<u8>(block, self.cube_at) == Some(1) }
    }

    // Whether the block at `block` is leaves: its type is asked in the book, and its name is read the first time.
    //
    // Safety: `block` is a live game block or 0.
    unsafe fn is_leaf(&self, block: usize) -> bool {
        // SAFETY: a live block holds its block type pointer.
        let block_type = unsafe { ObjectRead::pointer(block, self.block_type_at) };
        let Some(block_type) = block_type.filter(|block_type| *block_type != 0) else { return false };
        if let Some(known) = self.leaves.get(block_type) {
            return known;
        }
        // SAFETY: a live block type holds the `HashedString` of its full name at the entry's offset.
        let name = unsafe { self.names.read(block_type + self.full_name_at) };
        let leaf = name.as_deref().is_some_and(TintLeafBook::is_leaf_name);
        self.leaves.learn(block_type, leaf);
        leaf
    }

    // Whether a whole cube is at `pos`; with `leaves`, leaves count too.
    //
    // Safety: `region` is the live block source of the running build, on its thread.
    unsafe fn is_whole_at(&self, region: usize, pos: [i32; 3], leaves: bool) -> bool {
        // SAFETY: the function's contract; the block source of the build is read on its thread, as the game's own
        // tessellation reads it, and gives a live block, air where it has none.
        unsafe {
            let block = self.reads.block_address(region, pos);
            self.is_cube(block) || (leaves && self.is_leaf(block))
        }
    }

    // Whether the edge `side` of `face`, of a leaf block or not, gets a line.
    //
    // Safety: `region` is the live block source of the running build, on its thread.
    unsafe fn has_line(&self, section: &TintSection, region: usize, face: &BlockFace, side: usize, leaf: bool) -> bool {
        if section.tint().lines == TintLines::Grid {
            return TintPainter::grid_line(face, side);
        }
        let next = face.neighbour(side);
        // SAFETY: the function's contract.
        let same = unsafe { self.matches(section, section.biome_beside(self.chunks, region, next)) };
        // SAFETY: the function's contract.
        let next_is_whole = same && unsafe { self.is_whole_at(region, next, leaf) };
        // SAFETY: the function's contract.
        let over_is_whole = next_is_whole && unsafe { self.is_whole_at(region, face.over(side), leaf) };
        TintPainter::flat_line(same, next_is_whole, over_is_whole)
    }

    // Gives each edge with a line its strip: a strip of a block built before it is made longer when it ends there, and
    // the others are cut from the game's own copies of the block. Gives the quads added to the mesh.
    //
    // Safety: as `paint`, with the block's quads in the vertices `first` up to `last`.
    unsafe fn lines(
        section: &mut TintSection,
        list: *mut TessellatorLayout,
        pos: [i32; 3],
        (first, last): (usize, usize),
        edges: &[u8],
        call: &impl Fn() -> u64,
    ) -> usize {
        let Some(solid) = section.solid_uv() else { return 0 };
        let [red, green, blue] = section.tint().line_color;
        let color = u32::from_le_bytes([red, green, blue, u8::MAX]);
        let quads = (last - first) / Self::QUAD;
        let mut wanted = [(0u8, 0u8); Self::MAX_QUADS * Self::QUAD];
        // SAFETY: the function's contract.
        let count = Boundary::run(0, || unsafe { Self::join(section, list, pos, first, (edges, color), &mut wanted) });
        let mut block = None;
        let mut done = 0;
        while done < count {
            // SAFETY: the game's live tessellator, that no one else holds.
            let (from, columns, before, held, indices) = unsafe {
                let list = &mut *list;
                let (from, indices) = (list.mesh_data.positions.len(), list.mesh_data.indices.len());
                let columns = MeshColumns::of(list);
                let before = columns.lens();
                (from, columns, before, list.count, indices)
            };
            // The game call stays outside `Boundary::run`.
            call();
            let shaped = Boundary::run(None, || {
                // SAFETY: the game's live tessellator; the copy is what lies from `before` on.
                unsafe {
                    let after = columns.lens();
                    let data = &(*list).mesh_data;
                    // Every value of the copy belongs to one of its quads, and nothing but its vertices was added.
                    let fits = data.indices.len() == indices
                        && data.positions.len() == from + quads * Self::QUAD
                        && data.colors.len() == data.positions.len()
                        && data.texture_uvs[0].len() == data.positions.len()
                        && (*list).count == held.wrapping_add((quads * Self::QUAD) as u32)
                        && before[MeshColumns::FACES] * Self::QUAD == from
                        && after[MeshColumns::FACES] * Self::QUAD == data.positions.len()
                        && (0..MeshColumns::COUNT).all(|at| (after[at] - before[at]).is_multiple_of(quads));
                    if !fits {
                        return None;
                    }
                    let each: [usize; MeshColumns::COUNT] = std::array::from_fn(|at| (after[at] - before[at]) / quads);
                    // The block's own values lie right before its first copy.
                    let own = match block {
                        Some(own) => own,
                        None => {
                            let own: [usize; MeshColumns::COUNT] =
                                std::array::from_fn(|at| before[at].saturating_sub(each[at] * quads));
                            *block.insert(own)
                        }
                    };
                    let taken = (count - done).min(quads);
                    for (slot, (quad, side)) in wanted[done..done + taken].iter().enumerate() {
                        let (quad, side) = (usize::from(*quad), usize::from(*side));
                        columns.copy_quad(&each, (&own, quad), (&before, slot));
                        Self::shape(
                            section,
                            list,
                            pos,
                            (first + quad * Self::QUAD, from + slot * Self::QUAD),
                            side,
                            (solid, color),
                        );
                    }
                    columns.truncate(&std::array::from_fn(|at| before[at] + each[at] * taken));
                    (*list).count = held.wrapping_add((taken * Self::QUAD) as u32);
                    Some(taken)
                }
            });
            let Some(taken) = shaped else {
                // SAFETY: as above.
                Boundary::run((), || unsafe { Self::hide(list, first, from) });
                return done + quads;
            };
            done += taken;
        }
        done
    }

    // Makes the strips of earlier blocks longer by the lines of this one, and puts the quad and the side of each line that
    // no strip took into `wanted`; gives how many those are.
    //
    // Safety: a live tessellator that no other code writes, with the block's quads from `first` on.
    unsafe fn join(
        section: &mut TintSection,
        list: *mut TessellatorLayout,
        pos: [i32; 3],
        first: usize,
        (edges, color): (&[u8], u32),
        wanted: &mut [(u8, u8)],
    ) -> usize {
        // SAFETY: the function's contract.
        let data = unsafe { &mut (*list).mesh_data };
        let positions = BlockMesher::slice(&mut data.positions);
        let colors = data.colors.as_slice();
        let mut count = 0;
        for (quad, edge) in edges.iter().enumerate().filter(|(_, edge)| **edge != 0) {
            let Some(face) =
                positions[first + quad * Self::QUAD..].first_chunk::<4>().and_then(|quad| BlockFace::of(quad, pos))
            else {
                continue;
            };
            for side in (0..Self::QUAD).filter(|side| edge >> side & 1 == 1) {
                let strip = TintPainter::strip(&face, side);
                let along = face.along(side);
                let key = |by: i32| {
                    let beside = std::array::from_fn(|axis| pos[axis].wrapping_add(by * along[axis]));
                    TintStripBook::key(beside, face.normal(), face.step(side))
                };
                let joined = [-1, 1].into_iter().find_map(|by| {
                    let at = section.strips().get(key(by))?;
                    // The book can hold a strip of another list: what lies there must be a line that ends at this one.
                    if colors.get(at) != Some(&color) {
                        return None;
                    }
                    let held = positions.get_mut(at..)?.first_chunk_mut::<4>()?;
                    TintPainter::join(held, &strip).then_some(at)
                });
                match joined {
                    Some(at) => section.strips().note(key(0), at),
                    None => {
                        wanted[count] = (quad as u8, side as u8);
                        count += 1;
                    }
                }
            }
        }
        count
    }

    // Turns the quad at the vertex `copy` into the line of the edge `side` of the block's quad at the vertex `block`.
    //
    // Safety: a live tessellator that no other code writes, with both quads in it.
    unsafe fn shape(
        section: &mut TintSection,
        list: *mut TessellatorLayout,
        pos: [i32; 3],
        (block, copy): (usize, usize),
        side: usize,
        (solid, color): ([f32; 2], u32),
    ) {
        // SAFETY: the function's contract.
        let data = unsafe { &mut (*list).mesh_data };
        let end = data.positions.len();
        let positions = BlockMesher::slice(&mut data.positions);
        let Some(face) = positions[block..].first_chunk::<4>().and_then(|quad| BlockFace::of(quad, pos)) else {
            let at = positions[block];
            positions[copy..copy + Self::QUAD].fill(at);
            return;
        };
        positions[copy..copy + Self::QUAD].copy_from_slice(&TintPainter::strip(&face, side));
        BlockMesher::slice(&mut data.colors)[copy..copy + Self::QUAD].fill(color);
        let [texture, light, other] = &mut data.texture_uvs;
        BlockMesher::slice(texture)[copy..copy + Self::QUAD].fill(solid);
        if light.len() == end {
            BlockMesher::slice(light)[copy..copy + Self::QUAD].fill(Self::LINE_LIGHT);
        }
        // The strip starts at corner `side`, so a value the corners differ in turns with it.
        if other.len() == end {
            BlockMesher::slice(other)[copy..copy + Self::QUAD].rotate_left(side);
        }
        section.strips().note(TintStripBook::key(pos, face.normal(), face.step(side)), copy);
    }

    // Gives every vertex from `from` on the position of the block's first vertex, so the copy has no area.
    //
    // Safety: a live tessellator that no other code writes.
    unsafe fn hide(list: *mut TessellatorLayout, first: usize, from: usize) {
        // SAFETY: the function's contract.
        let positions = BlockMesher::slice(unsafe { &mut (*list).mesh_data.positions });
        let at = positions.get(first).copied();
        if let (Some(at), Some(copy)) = (at, positions.get_mut(from..)) {
            copy.fill(at);
        }
    }
}
