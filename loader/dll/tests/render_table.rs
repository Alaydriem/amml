use std::ffi::c_void;
use std::mem::MaybeUninit;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use amml::{
    ActorAdapter, BiomeTintAdapter, BlockMeshParts, BlockReadAdapter, CameraAdapter, ClientAdapter, MeshLayout,
    ModListener, ModLoader, RenderLevelDetours, SessionAdapter, TextureAdapter, TextureCalls, WorldAdapter,
    WorldRenderAdapter,
};
use amml_abi::{
    AmmlApi, AmmlBand, AmmlBiomeTint, AmmlBlockPos, AmmlColorQuad, AmmlEventContext, AmmlEventHeader, AmmlMeshId,
    AmmlMeshStyle, AmmlPhase, AmmlPose, AmmlRenderTable, AmmlRgba, AmmlRotation, AmmlServices, AmmlStatus, AmmlStr,
    AmmlTransform, AmmlVec3, CameraSetup, WorldRendered,
};
use amml_runtime::{ModRegistry, RebuildQueue, TextureJob, TintRange};

use crate::support::{
    ActorGame, CLIENT_A, CameraGame, ChunkKind, ClientGame, EchoMod, EventsMod, GAME_CLIENT_A, Harness, HeapProbe,
    LogFile, MeshGame, RenderGame, SessionGame, Step, TintGame,
};

// What the `render.world_rendered` listener saw, one line per event.
static SEEN: Mutex<Vec<String>> = Mutex::new(Vec::new());
// The address of the loader's render table, for the listener.
static TABLE: AtomicUsize = AtomicUsize::new(0);

const POSITION: [f32; 3] = [12.5, 70.0, -3.25];

fn table() -> &'static AmmlRenderTable {
    // SAFETY: `TABLE` holds the address of the loader's render table, which lives for the process.
    unsafe { &*std::ptr::with_exposed_provenance::<AmmlRenderTable>(TABLE.load(Ordering::SeqCst)) }
}

fn camera(frame: u64) -> (AmmlStatus, AmmlVec3) {
    let mut out = AmmlVec3::default();
    // SAFETY: the table is live; `out` is writable for the call.
    let status = unsafe { (table().canvas_camera_position)(frame, &raw mut out) };
    (status, out)
}

unsafe extern "C" fn on_rendered(
    event: *mut AmmlEventHeader,
    context: *const AmmlEventContext,
    _: *mut c_void,
) -> AmmlStatus {
    // SAFETY: the loader raises `render.world_rendered` with a `WorldRendered` and a live context.
    let (rendered, context) = unsafe { (&*event.cast::<WorldRendered>(), &*context) };
    let frame = rendered.frame_id;
    let (own, position) = camera(frame);
    let (next, _) = camera(frame + 1);
    let (zero, _) = camera(0);
    // The frame id is the dispatch of this thread only.
    let other_thread = std::thread::spawn(move || camera(frame).0).join().unwrap();
    SEEN.lock().unwrap().push(format!(
        "frame={frame} vibrant={} thread={} own={} position={},{},{} next={} zero={} other_thread={}",
        rendered.vibrant, context.thread.0, own.0, position.x, position.y, position.z, next.0, zero.0, other_thread.0,
    ));
    AmmlStatus::OK
}

fn seen() -> Vec<String> {
    SEEN.lock().unwrap().clone()
}

// The session and world render adapters over the stand-ins, the table of the loader found, and a `WorldRendered`
// listener when `listen` is true.
fn start(listen: bool) -> Harness {
    let harness = Harness::start_with_entries(&RenderGame::entries(&[]));
    SessionAdapter::install(harness.state);
    WorldRenderAdapter::install(harness.state);
    // SAFETY: the loader's tables live for the process.
    let services = unsafe { AmmlApi::services(harness.state.api()) }.unwrap();
    // SAFETY: as above.
    let render = unsafe { AmmlServices::render(services) }.unwrap();
    TABLE.store(render.expose_provenance(), Ordering::SeqCst);
    if listen {
        let listener = ModListener { owner: 0, callback: on_rendered, user: 0 };
        assert!(harness.state.events().listen("render.world_rendered", 1, AmmlBand::NORMAL, listener).is_ok());
    }
    harness
}

fn join() {
    SessionGame::frame();
    SessionGame::set_player(0x5000);
    SessionGame::start_join(&CLIENT_A, [0; 7]);
    SessionGame::update(&CLIENT_A);
}

#[test]
fn canvas_call_with_another_frame_id_is_refused() {
    let harness = start(true);
    join();
    RenderGame::set_camera(Some(POSITION));

    RenderGame::render();

    // The own frame answers; the next frame, the frame 0 and the frame from another thread are refused.
    assert_eq!(
        seen(),
        [format!(
            "frame=1 vibrant=0 thread=0 own=0 position=12.5,70,-3.25 next={} zero={} other_thread={}",
            AmmlStatus::REFUSED.0,
            AmmlStatus::REFUSED.0,
            AmmlStatus::REFUSED.0
        )]
    );
    // After the dispatch the frame is refused.
    assert_eq!(camera(1).0, AmmlStatus::REFUSED);
    assert_eq!(RenderGame::render_calls(), 1);
    drop(harness);
}

#[test]
fn a_frame_without_a_view_gives_failed() {
    let _harness = start(true);
    join();
    RenderGame::set_camera(None);

    RenderGame::render();

    let line = &seen()[0];
    assert!(line.contains(&format!("own={}", AmmlStatus::FAILED.0)), "{line}");
}

#[test]
fn each_dispatch_has_a_new_frame_id() {
    let _harness = start(true);
    join();
    RenderGame::set_camera(Some(POSITION));

    RenderGame::render();
    RenderGame::render();

    let frames: Vec<String> = seen().iter().map(|line| line.split(' ').next().unwrap().to_string()).collect();
    assert_eq!(frames, ["frame=1", "frame=2"]);
}

#[test]
fn nothing_is_raised_before_a_world_is_joined() {
    let _harness = start(true);
    SessionGame::frame();
    RenderGame::set_camera(Some(POSITION));

    RenderGame::render();

    assert!(seen().is_empty());
    assert_eq!(RenderGame::render_calls(), 1);
}

#[test]
fn without_a_listener_the_original_runs_and_nothing_is_raised() {
    let _harness = start(false);
    join();
    RenderGame::set_camera(Some(POSITION));

    RenderGame::render();

    assert!(seen().is_empty());
    assert_eq!(RenderGame::render_calls(), 1);
}

#[test]
fn a_mesh_free_for_an_unknown_mod_is_an_invalid_argument() {
    let _harness = start(false);
    let mesh = AmmlMeshId { id: 1, generation: 0, _reserved: 0 };

    // SAFETY: the table is live; the view lives for the call.
    let status = unsafe { (table().mesh_free)(AmmlStr::from_str("@nobody/none"), mesh) };

    assert_eq!(status, AmmlStatus::INVALID_ARGUMENT);
}

#[test]
fn lighting_work_still_runs_in_the_shared_detour() {
    let harness = start(false);
    // No lighting entry resolves here, so the lighting adapter hooks nothing; its flag is set by hand, as its install
    // does after the terrain hooks are in.
    amml::LightingAdapter::install(harness.state);
    RenderLevelDetours::set(RenderLevelDetours::LIGHTING, true);
    SessionGame::frame();
    RenderGame::set_camera(Some(POSITION));

    RenderGame::render();

    // The lighting step ran on the game thread before the game's own call, and the game's call ran once.
    let line = "lighting render thread {\"game\":true}";
    let log = LogFile::wait_for(&harness.logs().join("loader.log"), line);
    assert!(log.contains(line), "{log}");
    assert_eq!(RenderGame::render_calls(), 1);
}

#[test]
fn camera_position_picks_the_view_of_the_running_renderer() {
    let _harness = start(true);
    join();
    let other = [1.0, 2.0, 3.0];
    RenderGame::set_views(POSITION, &[other, POSITION]);

    RenderGame::render();

    let line = &seen()[0];
    assert!(line.contains("own=0 position=12.5,70,-3.25"), "{line}");
}

#[test]
fn no_view_of_the_running_renderer_gives_failed() {
    let _harness = start(true);
    join();
    RenderGame::set_views(POSITION, &[[1.0, 2.0, 3.0]]);

    RenderGame::render();

    let line = &seen()[0];
    assert!(line.contains(&format!("own={}", AmmlStatus::FAILED.0)), "{line}");
}

// The camera position the `camera.setup` listener sets while `POSE_ON`.
const POSED: [f32; 3] = [40.0, 90.0, 8.0];
static POSE_ON: AtomicBool = AtomicBool::new(true);

unsafe extern "C" fn on_setup(event: *mut AmmlEventHeader, _: *const AmmlEventContext, _: *mut c_void) -> AmmlStatus {
    // SAFETY: the loader raises `camera.setup` with a `CameraSetup`.
    let setup = unsafe { &*event.cast::<CameraSetup>() };
    if setup.header.phase == AmmlPhase::BEFORE && POSE_ON.load(Ordering::SeqCst) {
        let pose = AmmlPose {
            position: AmmlVec3 { x: POSED[0], y: POSED[1], z: POSED[2] },
            rotation: AmmlRotation { yaw: 90.0, pitch: 0.0 },
            roll: 0.0,
        };
        CameraAdapter::get().unwrap().set_pose(0, setup.frame_id, pose).unwrap();
    }
    AmmlStatus::OK
}

// As `start(true)` in a joined world, with the camera adapter over the stand-ins of `CameraGame` and a listener that
// sets the pose `POSED`.
fn start_with_pose() -> Harness {
    let mut entries = RenderGame::entries(&[]);
    // The target follows the renderer's camera position, which is at 40h in `RenderGame`.
    let camera = CameraGame::entries(&[], &[("LevelRendererCamera.mCameraTargetPos", 0x4C)]);
    for entry in camera {
        if entries.iter().all(|(id, _)| *id != entry.0) {
            entries.push(entry);
        }
    }
    let harness = Harness::start_with_entries(&entries);
    SessionAdapter::install(harness.state);
    CameraAdapter::install(harness.state);
    WorldRenderAdapter::install(harness.state);
    // SAFETY: the loader's tables live for the process.
    let services = unsafe { AmmlApi::services(harness.state.api()) }.unwrap();
    // SAFETY: as above.
    let render = unsafe { AmmlServices::render(services) }.unwrap();
    TABLE.store(render.expose_provenance(), Ordering::SeqCst);
    let events = harness.state.events();
    let rendered = ModListener { owner: 0, callback: on_rendered, user: 0 };
    assert!(events.listen("render.world_rendered", 1, AmmlBand::NORMAL, rendered).is_ok());
    let setup = ModListener { owner: 0, callback: on_setup, user: 0 };
    assert!(events.listen("camera.setup", 1, AmmlBand::NORMAL, setup).is_ok());
    let mut identity = [[0.0; 4]; 4];
    for (index, column) in identity.iter_mut().enumerate() {
        column[index] = 1.0;
    }
    CameraGame::reset(identity);
    join();
    harness
}

// The part of a game frame that sets the camera up and fills the view object.
fn camera_frame() {
    SessionGame::frame();
    CameraGame::setup(0.5);
    CameraGame::create();
}

#[test]
fn a_pose_position_picks_the_view_of_the_running_renderer() {
    let _harness = start_with_pose();
    camera_frame();
    assert_eq!(CameraGame::view()[0], POSED);
    // The renderer holds the position of the game's camera, the view the one of the pose.
    RenderGame::set_views(POSITION, &[POSED]);

    RenderGame::render();

    let line = &seen()[0];
    assert!(line.contains("own=0 position=40,90,8"), "{line}");
}

#[test]
fn a_pose_of_the_camera_frame_before_still_matches() {
    let _harness = start_with_pose();
    camera_frame();
    // A new camera frame starts before the view of the last one is drawn.
    SessionGame::frame();
    CameraGame::setup(0.5);
    RenderGame::set_views(POSITION, &[POSED]);

    RenderGame::render();

    let line = &seen()[0];
    assert!(line.contains("own=0 position=40,90,8"), "{line}");
}

#[test]
fn two_frames_without_a_pose_match_only_the_game_camera() {
    let _harness = start_with_pose();
    camera_frame();
    POSE_ON.store(false, Ordering::SeqCst);
    camera_frame();
    camera_frame();

    RenderGame::set_views(POSITION, &[POSED]);
    RenderGame::render();
    RenderGame::set_views(POSITION, &[POSED, POSITION]);
    RenderGame::render();

    let lines = seen();
    assert!(lines[0].contains(&format!("own={}", AmmlStatus::FAILED.0)), "{lines:?}");
    assert!(lines[1].contains("own=0 position=12.5,70,-3.25"), "{lines:?}");
}

#[test]
fn a_view_that_is_not_at_the_pose_gives_failed() {
    let _harness = start_with_pose();
    camera_frame();
    RenderGame::set_views(POSITION, &[[1.0, 2.0, 3.0]]);

    RenderGame::render();

    let line = &seen()[0];
    assert!(line.contains(&format!("own={}", AmmlStatus::FAILED.0)), "{line}");
}

#[test]
fn the_graphics_mode_is_read_only_with_a_listener_or_a_mesh() {
    let _harness = start(false);
    let adapter = WorldRenderAdapter::get().unwrap();
    assert!(!adapter.reads_graphics_mode());

    let _with_listener = start_listener();

    assert!(adapter.reads_graphics_mode());
}

// The module of the mod that `start_with_mod` loads.
const MODULE: &str = "@events/events";

// What the build listener saw, one status per call.
static BUILDS: Mutex<Vec<i32>> = Mutex::new(Vec::new());

fn quads(count: usize) -> Vec<AmmlColorQuad> {
    vec![AmmlColorQuad { corners: [AmmlVec3::default(); 4], rgba: AmmlRgba { r: 255, g: 255, b: 255, a: 255 } }; count]
}

fn overlay() -> AmmlMeshStyle {
    AmmlMeshStyle { blend: AmmlMeshStyle::BLEND_ALPHA, depth_test: 1, ..AmmlMeshStyle::default() }
}

// The style of `MeshStyle::GHOST`: the blend-block material with the terrain atlas.
fn ghost() -> AmmlMeshStyle {
    AmmlMeshStyle {
        blend: AmmlMeshStyle::BLEND_ALPHA,
        depth_test: 1,
        depth_write: 1,
        two_sided: 0,
        light: AmmlMeshStyle::LIGHT_FULL,
        texture: AmmlMeshStyle::TEXTURE_TERRAIN_ATLAS,
        _reserved: [0; 2],
    }
}

fn build(frame: u64, quads: &[AmmlColorQuad], style: AmmlMeshStyle) -> AmmlStatus {
    let mut out = AmmlMeshId::default();
    // SAFETY: the table is live; the module, the quads and `out` live for the call.
    unsafe {
        (table().mesh_build.unwrap())(
            AmmlStr::from_str(MODULE),
            frame,
            quads.as_ptr(),
            quads.len() as u32,
            style,
            &raw mut out,
        )
    }
}

unsafe extern "C" fn on_rendered_build(
    event: *mut AmmlEventHeader,
    _: *const AmmlEventContext,
    _: *mut c_void,
) -> AmmlStatus {
    // SAFETY: the loader raises `render.world_rendered` with a `WorldRendered`.
    let frame = unsafe { &*event.cast::<WorldRendered>() }.frame_id;
    let statuses = [
        build(frame, &quads(8192), overlay()),
        build(frame, &quads(1), AmmlMeshStyle { light: AmmlMeshStyle::LIGHT_WORLD, ..overlay() }),
        build(frame, &quads(1), AmmlMeshStyle { texture: AmmlMeshStyle::TEXTURE_TERRAIN_ATLAS, ..overlay() }),
        build(frame, &quads(0), overlay()),
        build(frame + 1, &quads(1), overlay()),
        build(frame, &quads(1), ghost()),
    ];
    BUILDS.lock().unwrap().extend(statuses.map(|status| status.0));
    AmmlStatus::OK
}

// The render adapters over the stand-ins with one loaded mod, the render table found, and a listener that builds.
fn start_with_mod() -> Harness {
    let harness = Harness::start_with_entries(&RenderGame::entries(&[]));
    SessionAdapter::install(harness.state);
    WorldRenderAdapter::install(harness.state);
    let plain = EventsMod::build("plain", &[]);
    harness.install_mod("events", "events", &plain, "events.dll", 3);
    let scan = ModRegistry::new(ModRegistry::MAX_MODS).scan(&harness.mods()).unwrap();
    assert!(ModLoader::new(harness.state).load_all(&scan.mods).iter().all(|report| report.is_ok()));
    // SAFETY: the loader's tables live for the process.
    let services = unsafe { AmmlApi::services(harness.state.api()) }.unwrap();
    // SAFETY: as above.
    let render = unsafe { AmmlServices::render(services) }.unwrap();
    TABLE.store(render.expose_provenance(), Ordering::SeqCst);
    let listener = ModListener { owner: 0, callback: on_rendered_build, user: 0 };
    assert!(harness.state.events().listen("render.world_rendered", 1, AmmlBand::NORMAL, listener).is_ok());
    harness
}

// A `WorldRendered` listener of owner 0 on the running harness.
fn start_listener() -> amml_runtime::ListenerId {
    let state = amml::LoaderState::get().unwrap();
    let listener = ModListener { owner: 0, callback: on_rendered, user: 0 };
    state.events().listen("render.world_rendered", 1, AmmlBand::NORMAL, listener).unwrap()
}

#[test]
fn quad_count_above_max_is_refused() {
    let _harness = start_with_mod();
    join();
    RenderGame::set_camera(Some(POSITION));

    RenderGame::render();

    let builds = BUILDS.lock().unwrap().clone();
    assert_eq!(builds[0], AmmlStatus::REFUSED.0);
    // No quad was read and no game function was called.
    assert!(MeshGame::log().is_empty(), "{:?}", MeshGame::log());
    // An empty build is an invalid argument, a build for another frame is refused.
    assert_eq!(builds[3..5], [AmmlStatus::INVALID_ARGUMENT.0, AmmlStatus::REFUSED.0]);
}

#[test]
fn world_light_is_not_available() {
    let _harness = start_with_mod();
    join();
    RenderGame::set_camera(Some(POSITION));

    RenderGame::render();

    // The area is offered (the count check runs after the area check), and `MeshLight::World` and
    // `MeshTexture::TerrainAtlas` are not served in this version.
    let builds = BUILDS.lock().unwrap().clone();
    assert_eq!(builds[0], AmmlStatus::REFUSED.0);
    assert_eq!(builds[1..3], [AmmlStatus::NOT_AVAILABLE.0, AmmlStatus::NOT_AVAILABLE.0]);
    assert!(MeshGame::log().is_empty(), "{:?}", MeshGame::log());
}

// What the draw listener did, one line per call: `build=<status>`, `draw=<status>`.
static DRAWN: Mutex<Vec<String>> = Mutex::new(Vec::new());
// The mesh the draw listener built, as `id`, `generation`; 0 before the first build.
static BUILT: Mutex<(u64, u32)> = Mutex::new((0, 0));
// The draws the listener makes in one frame.
static DRAWS_PER_FRAME: AtomicUsize = AtomicUsize::new(1);
// Whether the listener asks for a two-sided mesh.
static TWO_SIDED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn drawn() -> Vec<String> {
    DRAWN.lock().unwrap().clone()
}

// Builds one two-quad mesh at the first frame that allows it, then draws it `DRAWS_PER_FRAME` times each frame.
unsafe extern "C" fn on_rendered_draw(
    event: *mut AmmlEventHeader,
    _: *const AmmlEventContext,
    _: *mut c_void,
) -> AmmlStatus {
    // SAFETY: the loader raises `render.world_rendered` with a `WorldRendered`.
    let frame = unsafe { &*event.cast::<WorldRendered>() }.frame_id;
    let mut built = BUILT.lock().unwrap();
    if built.0 == 0 {
        let mut out = AmmlMeshId::default();
        let quads = quads(2);
        let style = AmmlMeshStyle { two_sided: u8::from(TWO_SIDED.load(Ordering::SeqCst)), ..overlay() };
        // SAFETY: the table is live; the module, the quads and `out` live for the call.
        let status = unsafe {
            (table().mesh_build.unwrap())(AmmlStr::from_str(MODULE), frame, quads.as_ptr(), 2, style, &raw mut out)
        };
        DRAWN.lock().unwrap().push(format!("build={}", status.0));
        if status == AmmlStatus::OK {
            *built = (out.id, out.generation);
        }
        return AmmlStatus::OK;
    }
    let mesh = AmmlMeshId { id: built.0, generation: built.1, _reserved: 0 };
    let transform = AmmlTransform {
        origin: AmmlBlockPos { x: 10, y: 64, z: -3 },
        offset: AmmlVec3 { x: 0.5, y: 0.0, z: 0.0 },
        scale: 1.0,
        yaw_degrees: 0.0,
    };
    for _ in 0..DRAWS_PER_FRAME.load(Ordering::SeqCst) {
        // SAFETY: the table is live; the module and the transform live for the call.
        let status = unsafe { (table().mesh_draw.unwrap())(AmmlStr::from_str(MODULE), frame, mesh, &transform) };
        DRAWN.lock().unwrap().push(format!("draw={}", status.0));
    }
    AmmlStatus::OK
}

fn texture_calls() -> TextureCalls {
    TextureCalls {
        resource_location_ctor: 1,
        image_buffer_ctor: 1,
        image_buffer_words: 6,
        buffer_deleter: 0,
        buffer_data: 8,
        buffer_size: 16,
        upload: 1,
        group_get: 1,
        unload: 1,
        group_base: 0x18,
        get_texture_group_slot: 1,
        context_get_texture_slot: 1,
    }
}

// The render adapters and the texture adapter over the stand-ins with one loaded mod, and the draw listener.
fn start_drawing() -> Harness {
    let harness = Harness::start_with_entries(&RenderGame::entries(&[]));
    SessionAdapter::install(harness.state);
    assert!(TextureAdapter::install_with(harness.state, texture_calls()));
    WorldRenderAdapter::install(harness.state);
    let plain = EventsMod::build("plain", &[]);
    harness.install_mod("events", "events", &plain, "events.dll", 3);
    let scan = ModRegistry::new(ModRegistry::MAX_MODS).scan(&harness.mods()).unwrap();
    assert!(ModLoader::new(harness.state).load_all(&scan.mods).iter().all(|report| report.is_ok()));
    // SAFETY: the loader's tables live for the process.
    let services = unsafe { AmmlApi::services(harness.state.api()) }.unwrap();
    // SAFETY: as above.
    let render = unsafe { AmmlServices::render(services) }.unwrap();
    TABLE.store(render.expose_provenance(), Ordering::SeqCst);
    let listener = ModListener { owner: 0, callback: on_rendered_draw, user: 0 };
    assert!(harness.state.events().listen("render.world_rendered", 1, AmmlBand::NORMAL, listener).is_ok());
    MeshGame::set_material(MeshGame::GAME_BYTES);
    harness
}

// A stand-in `shared_ptr` control block with `uses` uses: vtable, uses, weaks.
fn control_block(uses: i32) -> usize {
    let block: &'static mut [i32; 4] = Box::leak(Box::new([0, 0, uses, 1]));
    std::ptr::from_mut(block) as usize
}

fn uses(control: usize) -> i32 {
    // SAFETY: a leaked block of `control_block`.
    unsafe { ((control + 8) as *const i32).read() }
}

// Answers the loader's white texture upload as the texture pump and the game would: the book holds a `TexturePtr`
// whose two control blocks are `controls`, and the texture is ready.
fn give_white_texture(controls: [usize; 2]) {
    let book = TextureAdapter::get().unwrap().book();
    let work = book.take_work(0);
    let key = work
        .jobs
        .iter()
        .find_map(|job| match job {
            TextureJob::Upload { key, .. } => Some(*key),
            TextureJob::Bind { .. } => None,
        })
        .unwrap();
    let held: &'static mut [usize; 4] = Box::leak(Box::new([0x1000, controls[0], 0x2000, controls[1]]));
    book.uploaded(key);
    assert!(book.bound(key, std::ptr::from_mut(held) as usize));
    book.mark_ready(key);
}

// Joins, renders the build frame and the first draw frame (which asks for the white texture), then gives the texture.
fn build_and_get_texture(controls: [usize; 2]) {
    join();
    RenderGame::set_camera(Some(POSITION));
    RenderGame::render();
    RenderGame::render();
    give_white_texture(controls);
}

#[test]
fn draw_gives_the_game_a_list_it_may_destroy() {
    let _harness = start_drawing();
    let controls = [control_block(3), control_block(3)];
    build_and_get_texture(controls);
    DRAWS_PER_FRAME.store(4, Ordering::SeqCst);

    RenderGame::render();
    RenderGame::render();

    let ok = format!("draw={}", AmmlStatus::OK.0);
    assert_eq!(drawn().iter().filter(|line| **line == ok).count(), 8, "{:?}", drawn());
    assert_eq!(MeshGame::log().iter().filter(|line| line.starts_with("render ")).count(), 8);
    // The game destroyed element 0 of each list; the loader's copy took the uses it gave back.
    assert_eq!(controls.map(uses), [3, 3]);
}

#[test]
fn draw_pops_the_world_matrix_and_restores_the_shader_color() {
    let _harness = start_drawing();
    build_and_get_texture([control_block(1), control_block(1)]);

    RenderGame::render();

    let log = MeshGame::log();
    let draw: Vec<&String> = log.iter().skip_while(|line| *line != "name tag renderer").collect();
    assert_eq!(draw.len(), 5, "{log:?}");
    assert_eq!(draw[0], "name tag renderer");
    assert_eq!(draw[1], "constants");
    assert_eq!(draw[2], "push flag=1");
    assert!(draw[3].starts_with("render vertices=8 context=0x10 material=name_tag count=1 index=1 capture=0 optional=0 color=[1.0, 1.0, 1.0, 1.0]"), "{}", draw[3]);
    assert_eq!(draw[4], "pop");
    // Mesh point (0, 0, 0) at origin + offset - camera: (10.5 - 12.5, 64 - 70, -3 + 3.25).
    assert_eq!(MeshGame::popped_translation(), [-2.0, -6.0, 0.25]);
    assert_eq!(MeshGame::camera_dirty(), 1);
    assert_eq!(MeshGame::shader_color(), (MeshGame::FRAME_COLOR, 1));
}

#[test]
fn vibrant_draw_patches_then_restore_writes_the_kept_bytes_once() {
    let _harness = start_drawing();
    let adapter = WorldRenderAdapter::get().unwrap();
    adapter.set_vibrant(true);
    build_and_get_texture([control_block(1), control_block(1)]);

    RenderGame::render();
    let patched = MeshGame::material();
    adapter.world_left();
    RenderGame::render();
    let restored = MeshGame::material();
    MeshGame::set_material([9; 4]);
    RenderGame::render();

    assert_eq!(patched, [1, 6, 8, 0]);
    assert!(MeshGame::log().iter().any(|line| line.contains("material=wireframe")), "{:?}", MeshGame::log());
    assert_eq!(restored, MeshGame::GAME_BYTES);
    // The kept bytes are written once: a later frame leaves the material as it is.
    assert_eq!(MeshGame::material(), [9; 4]);
}

#[test]
fn a_failed_vertex_write_leaves_the_tessellator_closed() {
    let _harness = start_drawing();
    join();
    RenderGame::set_camera(Some(POSITION));
    HeapProbe::set_failing(true);

    RenderGame::render();
    HeapProbe::set_failing(false);

    assert_eq!(drawn(), [format!("build={}", AmmlStatus::FAILED.0)]);
    assert!(!MeshGame::tessellating());
    assert_eq!(
        MeshGame::log(),
        [
            "begin callback=empty mode=1 reserve=8",
            "clear",
            "end upload=2 vertices=0 count=0 name=15 mode=0",
            "dtor vertices=0"
        ]
    );
    // The tessellator works again for the next build.
    RenderGame::render();
    assert_eq!(drawn()[1], format!("build={}", AmmlStatus::OK.0));
}

#[test]
fn a_build_gives_begin_an_empty_debug_callback_by_reference() {
    let _harness = start_drawing();
    join();
    RenderGame::set_camera(Some(POSITION));

    RenderGame::render();

    assert_eq!(drawn(), [format!("build={}", AmmlStatus::OK.0)]);
    let begin = MeshGame::log().into_iter().find(|line| line.starts_with("begin ")).unwrap_or_default();
    assert_eq!(begin, "begin callback=empty mode=1 reserve=8");
}

// The vertex count of the first mesh the stand-in tessellator ended.
fn built_vertices() -> String {
    MeshGame::log().into_iter().find(|line| line.starts_with("end ")).unwrap_or_default()
}

#[test]
fn two_sided_writes_the_second_winding_for_the_name_tag_material() {
    let _harness = start_drawing();
    TWO_SIDED.store(true, Ordering::SeqCst);
    join();
    RenderGame::set_camera(Some(POSITION));

    RenderGame::render();

    // Two quads, each written in both windings.
    assert!(built_vertices().starts_with("end upload=0 vertices=16 "), "{}", built_vertices());
}

#[test]
fn two_sided_writes_one_winding_for_the_vibrant_material() {
    let _harness = start_drawing();
    TWO_SIDED.store(true, Ordering::SeqCst);
    WorldRenderAdapter::get().unwrap().set_vibrant(true);
    join();
    RenderGame::set_camera(Some(POSITION));

    RenderGame::render();

    // The wireframe material shows both sides of each quad already.
    assert!(built_vertices().starts_with("end upload=0 vertices=8 "), "{}", built_vertices());
}

#[test]
fn color_quads_with_ghost_style_are_not_available() {
    let _harness = start_with_mod();
    join();
    RenderGame::set_camera(Some(POSITION));

    RenderGame::render();

    // Colour quads carry no UV, so the terrain atlas cannot be drawn on them: only the block mesher makes such a mesh.
    let builds = BUILDS.lock().unwrap().clone();
    assert_eq!(builds[5], AmmlStatus::NOT_AVAILABLE.0);
    assert!(MeshGame::log().is_empty(), "{:?}", MeshGame::log());
}

// The ghost mesh the listener adopted, as `id`, `generation`; 0 before the first frame.
static GHOST: Mutex<(u64, u32)> = Mutex::new((0, 0));
// How the listener's ghost mesh is made: whether its first part is alpha-tested and whether it has a second part.
static GHOST_PARTS: Mutex<(bool, bool)> = Mutex::new((false, false));

// A zeroed game mesh that the loader destroys with the game destructor; its first word is the stand-in vertex count.
fn ghost_handle() -> usize {
    let mut mesh = Box::new(MaybeUninit::<MeshLayout>::zeroed());
    // SAFETY: the box holds the zeroed bytes of a mesh, larger than one word.
    unsafe { mesh.as_mut_ptr().cast::<u64>().write(6) };
    Box::into_raw(mesh) as usize
}

// At the first frame adopts one block mesh for the mod at owner 0 (what the block mesher does); at each later frame
// draws it once: `ghost draw=<status>`.
unsafe extern "C" fn on_rendered_ghost(
    event: *mut AmmlEventHeader,
    _: *const AmmlEventContext,
    _: *mut c_void,
) -> AmmlStatus {
    // SAFETY: the loader raises `render.world_rendered` with a `WorldRendered`.
    let frame = unsafe { &*event.cast::<WorldRendered>() }.frame_id;
    let mut ghost = GHOST.lock().unwrap();
    if ghost.0 == 0 {
        let (first_alpha_test, two) = *GHOST_PARTS.lock().unwrap();
        let second = if two { ghost_handle() } else { 0 };
        let parts = BlockMeshParts { first: ghost_handle(), second, first_alpha_test };
        let mesh = WorldRenderAdapter::get().unwrap().adopt_block_mesh(0, parts);
        *ghost = (mesh.id, mesh.generation);
        return AmmlStatus::OK;
    }
    let mesh = AmmlMeshId { id: ghost.0, generation: ghost.1, _reserved: 0 };
    let transform = AmmlTransform {
        origin: AmmlBlockPos { x: 10, y: 64, z: -3 },
        offset: AmmlVec3 { x: 0.5, y: 0.0, z: 0.0 },
        scale: 1.0,
        yaw_degrees: 0.0,
    };
    // SAFETY: the table is live; the module and the transform live for the call.
    let status = unsafe { (table().mesh_draw.unwrap())(AmmlStr::from_str(MODULE), frame, mesh, &transform) };
    DRAWN.lock().unwrap().push(format!("ghost draw={}", status.0));
    AmmlStatus::OK
}

// The render adapters over the stand-ins with one loaded mod and the ghost listener. The item renderer holds a blend
// material.
fn start_ghosting() -> Harness {
    start_ghosting_without(&[])
}

// As `start_ghosting`, with the game entries `without` left out.
fn start_ghosting_without(without: &[&str]) -> Harness {
    let harness = Harness::start_with_entries(&RenderGame::entries(without));
    SessionAdapter::install(harness.state);
    WorldRenderAdapter::install(harness.state);
    let plain = EventsMod::build("plain", &[]);
    harness.install_mod("events", "events", &plain, "events.dll", 3);
    let scan = ModRegistry::new(ModRegistry::MAX_MODS).scan(&harness.mods()).unwrap();
    assert!(ModLoader::new(harness.state).load_all(&scan.mods).iter().all(|report| report.is_ok()));
    // SAFETY: the loader's tables live for the process.
    let services = unsafe { AmmlApi::services(harness.state.api()) }.unwrap();
    // SAFETY: as above.
    let render = unsafe { AmmlServices::render(services) }.unwrap();
    TABLE.store(render.expose_provenance(), Ordering::SeqCst);
    let listener = ModListener { owner: 0, callback: on_rendered_ghost, user: 0 };
    assert!(harness.state.events().listen("render.world_rendered", 1, AmmlBand::NORMAL, listener).is_ok());
    MeshGame::set_material(MeshGame::GAME_BYTES);
    MeshGame::set_blend_ready(true);
    harness
}

// A joined world whose renderer holds the atlas `controls`; the first `render` adopts the mesh.
fn ghost_scene(controls: Option<[usize; 2]>) {
    join();
    RenderGame::set_camera(Some(POSITION));
    RenderGame::set_atlas(controls);
}

fn renders() -> Vec<String> {
    MeshGame::log().into_iter().filter(|line| line.starts_with("render ")).collect()
}

fn dtors() -> usize {
    MeshGame::log().iter().filter(|line| line.starts_with("dtor")).count()
}

fn ghost_ok() -> String {
    format!("ghost draw={}", AmmlStatus::OK.0)
}

fn ghost_status(status: AmmlStatus) -> String {
    format!("ghost draw={}", status.0)
}

#[test]
fn ghost_draw_copies_the_atlas_texture() {
    let _harness = start_ghosting();
    let controls = [control_block(3), control_block(3)];
    ghost_scene(Some(controls));

    RenderGame::render();
    RenderGame::render();
    RenderGame::render();

    assert_eq!(drawn(), [ghost_ok(), ghost_ok()]);
    let renders = renders();
    assert_eq!(renders.len(), 2, "{renders:?}");
    // Element 0 of the list is the renderer's atlas, and it holds a use of its own on each control block.
    for line in &renders {
        assert!(line.contains(" count=1 index=1 "), "{line}");
        assert!(line.contains(" atlas=true held=4"), "{line}");
    }
    // The game destroyed each list; the renderer's own uses are all that is left.
    assert_eq!(controls.map(uses), [3, 3]);
}

#[test]
fn ghost_draw_uses_the_blend_block_material() {
    let _harness = start_ghosting();
    ghost_scene(Some([control_block(1), control_block(1)]));

    RenderGame::render();
    RenderGame::render();

    assert_eq!(drawn(), [ghost_ok()]);
    let log = MeshGame::log();
    assert!(log.iter().any(|line| line == "item in hand renderer"), "{log:?}");
    assert!(renders()[0].starts_with("render vertices=6 context=0x10 material=blend "), "{:?}", renders());
    // The world's own materials are not touched or made.
    assert!(!log.iter().any(|line| line == "name tag renderer"), "{log:?}");
    assert_eq!(MeshGame::material(), MeshGame::GAME_BYTES);
    assert_eq!(log.iter().filter(|line| *line == "push flag=1").count(), 1);
    assert_eq!(log.iter().filter(|line| *line == "pop").count(), 1);
}

#[test]
fn ghost_draw_in_vibrant_visuals_uses_the_same_material() {
    let _harness = start_ghosting();
    WorldRenderAdapter::get().unwrap().set_vibrant(true);
    ghost_scene(Some([control_block(1), control_block(1)]));

    RenderGame::render();
    RenderGame::render();

    assert_eq!(drawn(), [ghost_ok()]);
    assert!(renders()[0].contains("material=blend "), "{:?}", renders());
    assert_eq!(MeshGame::material(), MeshGame::GAME_BYTES);
}

#[test]
fn ghost_draw_without_an_atlas_is_not_ready() {
    let _harness = start_ghosting();
    ghost_scene(None);

    RenderGame::render();
    RenderGame::render();

    assert_eq!(drawn(), [ghost_status(AmmlStatus::NOT_READY)]);
    assert!(renders().is_empty());
}

#[test]
fn ghost_draw_with_an_empty_blend_material_fails_and_keeps_the_atlas_uses() {
    let _harness = start_ghosting();
    MeshGame::set_blend_ready(false);
    let controls = [control_block(3), control_block(3)];
    ghost_scene(Some(controls));

    RenderGame::render();
    RenderGame::render();

    assert_eq!(drawn(), [ghost_status(AmmlStatus::FAILED)]);
    assert!(renders().is_empty());
    assert_eq!(controls.map(uses), [3, 3]);
}

#[test]
fn ghost_style_meshes_follow_the_canvas_free_rules() {
    let _harness = start_ghosting();
    ghost_scene(Some([control_block(3), control_block(3)]));
    RenderGame::render();
    RenderGame::render();
    let (id, generation) = *GHOST.lock().unwrap();
    let mesh = AmmlMeshId { id, generation, _reserved: 0 };
    let free = || {
        // SAFETY: the table is live; the module lives for the call.
        unsafe { (table().mesh_free)(AmmlStr::from_str(MODULE), mesh) }
    };

    let first = free();
    let second = free();
    // The game object waits for the render thread: nothing is destroyed at the free, and once at the next level pass.
    let before = dtors();
    RenderGame::render();
    let after = dtors();
    RenderGame::render();
    let last = dtors();

    assert_eq!((first, second), (AmmlStatus::OK, AmmlStatus::STALE));
    assert_eq!((before, after, last), (0, 1, 1));
    // The draw before the free was fine; the two after it are stale.
    assert_eq!(drawn(), [ghost_ok(), ghost_status(AmmlStatus::STALE), ghost_status(AmmlStatus::STALE)]);
    assert_eq!(renders().len(), 1);
}

#[test]
fn ghost_style_meshes_are_stale_after_the_world_is_left() {
    let _harness = start_ghosting();
    ghost_scene(Some([control_block(3), control_block(3)]));
    RenderGame::render();
    RenderGame::render();

    WorldRenderAdapter::get().unwrap().world_left();
    RenderGame::render();

    assert_eq!(drawn(), [ghost_ok(), ghost_status(AmmlStatus::STALE)]);
    assert_eq!(dtors(), 1);
}

// What the clip listener saw: the statuses of the calls and the matrix of the own frame.
static CLIPS: Mutex<Vec<String>> = Mutex::new(Vec::new());

unsafe extern "C" fn on_rendered_clip(
    event: *mut AmmlEventHeader,
    _: *const AmmlEventContext,
    _: *mut c_void,
) -> AmmlStatus {
    // SAFETY: the loader raises `render.world_rendered` with a `WorldRendered`.
    let frame = unsafe { &*event.cast::<WorldRendered>() }.frame_id;
    let clip = |frame: u64, out: *mut [[f32; 4]; 4]| {
        // SAFETY: the table is live; `out` is null or writable for the call.
        unsafe { (table().canvas_clip_matrix.unwrap())(frame, out) }
    };
    let mut matrix = [[f32::NAN; 4]; 4];
    let own = clip(frame, &raw mut matrix);
    let mut scratch = [[0.0; 4]; 4];
    let other = clip(frame + 1, &raw mut scratch);
    let null = clip(frame, std::ptr::null_mut());
    CLIPS.lock().unwrap().push(format!("own={} other={} null={} matrix={matrix:?}", own.0, other.0, null.0));
    AmmlStatus::OK
}

fn start_clipping() -> Harness {
    let harness = Harness::start_with_entries(&RenderGame::entries(&[]));
    SessionAdapter::install(harness.state);
    WorldRenderAdapter::install(harness.state);
    // SAFETY: the loader's tables live for the process.
    let services = unsafe { AmmlApi::services(harness.state.api()) }.unwrap();
    // SAFETY: as above.
    let render = unsafe { AmmlServices::render(services) }.unwrap();
    TABLE.store(render.expose_provenance(), Ordering::SeqCst);
    let listener = ModListener { owner: 0, callback: on_rendered_clip, user: 0 };
    assert!(harness.state.events().listen("render.world_rendered", 1, AmmlBand::NORMAL, listener).is_ok());
    harness
}

#[test]
fn clip_matrix_is_projection_times_view() {
    let _harness = start_clipping();
    // Columns: the view moves the world by (-2, -6, 0.25); the projection scales x and y and divides by depth.
    let view = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [-2.0, -6.0, 0.25, 1.0]];
    let projection = [[2.0, 0.0, 0.0, 0.0], [0.0, 3.0, 0.0, 0.0], [0.0, 0.0, -1.0, -1.0], [0.0, 0.0, -0.5, 0.0]];
    MeshGame::set_stacks(Some([view, projection]));
    join();
    RenderGame::set_camera(Some(POSITION));

    RenderGame::render();

    // Projection times view, by columns, as the old mod reads it; another frame and a null pointer are refused.
    let expected = [[2.0, 0.0, 0.0, 0.0], [0.0, 3.0, 0.0, 0.0], [0.0, 0.0, -1.0, -1.0], [-4.0, -18.0, -0.75, -0.25]];
    assert_eq!(
        *CLIPS.lock().unwrap(),
        [format!(
            "own={} other={} null={} matrix={expected:?}",
            AmmlStatus::OK.0,
            AmmlStatus::REFUSED.0,
            AmmlStatus::INVALID_ARGUMENT.0
        )]
    );
    // After the dispatch the frame is refused.
    let mut out = [[0.0; 4]; 4];
    // SAFETY: the table is live; `out` is writable.
    assert_eq!(unsafe { (table().canvas_clip_matrix.unwrap())(1, &raw mut out) }, AmmlStatus::REFUSED);
}

#[test]
fn clip_matrix_with_an_empty_stack_gives_failed() {
    let _harness = start_clipping();
    MeshGame::set_stacks(None);
    join();
    RenderGame::set_camera(Some(POSITION));

    RenderGame::render();

    let line = CLIPS.lock().unwrap()[0].clone();
    assert!(line.starts_with(&format!("own={} ", AmmlStatus::FAILED.0)), "{line}");
}

#[test]
fn an_alpha_tested_first_part_draws_with_alpha_test_and_the_second_part_blends() {
    let _harness = start_ghosting();
    *GHOST_PARTS.lock().unwrap() = (true, true);
    ghost_scene(Some([control_block(1), control_block(1)]));

    RenderGame::render();
    RenderGame::render();

    assert_eq!(drawn(), [ghost_ok()]);
    let renders = renders();
    assert_eq!(renders.len(), 2, "{renders:?}");
    assert!(renders[0].contains(" material=alpha_test "), "{renders:?}");
    assert!(renders[1].contains(" material=blend "), "{renders:?}");
    // Each draw had its own copy of the atlas.
    assert!(renders.iter().all(|line| line.contains(" atlas=true ")), "{renders:?}");
}

#[test]
fn a_first_part_that_is_not_alpha_tested_blends() {
    let _harness = start_ghosting();
    *GHOST_PARTS.lock().unwrap() = (false, true);
    ghost_scene(Some([control_block(1), control_block(1)]));

    RenderGame::render();
    RenderGame::render();

    let renders = renders();
    assert_eq!(renders.len(), 2, "{renders:?}");
    assert!(renders.iter().all(|line| line.contains(" material=blend ")), "{renders:?}");
}

#[test]
fn without_the_alpha_test_entry_an_alpha_tested_part_blends() {
    let _harness = start_ghosting_without(&["ItemInHandRenderer.mMatAlphaTestBlock"]);
    *GHOST_PARTS.lock().unwrap() = (true, false);
    ghost_scene(Some([control_block(1), control_block(1)]));

    RenderGame::render();
    RenderGame::render();

    assert_eq!(drawn(), [ghost_ok()]);
    let renders = renders();
    assert_eq!(renders.len(), 1, "{renders:?}");
    assert!(renders[0].contains(" material=blend "), "{renders:?}");
}

#[test]
fn a_freed_two_part_mesh_destroys_both_parts_once() {
    let _harness = start_ghosting();
    *GHOST_PARTS.lock().unwrap() = (true, true);
    ghost_scene(Some([control_block(1), control_block(1)]));
    RenderGame::render();

    SessionGame::exit();
    RenderGame::render();

    assert_eq!(dtors(), 2, "{:?}", MeshGame::log());
}

// The two loaded mods of the biome tint tests.
const HOLDER: &str = "@events/events";
// The mods load in the order of their ids.
const HOLDER_INDEX: usize = 1;
const OTHER_MOD: &str = "@echo/echo";
// The colour of the stand-in blocks multiplied by the tint of `lush`: red kept, green halved, blue gone.
const TINTED: u32 = 0xFF00_4080;
// The columns of the square around the camera at the view distance used when the game's cannot be read.
const COLUMNS: usize = 65 * 65;
const REBUILD_FRAMES: usize = COLUMNS.div_ceil(RebuildQueue::BATCH);

// The biome tint over the stand-ins with two loaded mods, the render table found.
fn start_tinting() -> Harness {
    let harness = Harness::start_with_entries(&TintGame::entries(&[]));
    SessionAdapter::install(harness.state);
    ClientAdapter::install(harness.state);
    ActorAdapter::install(harness.state);
    WorldAdapter::install(harness.state);
    BlockReadAdapter::install(harness.state);
    BiomeTintAdapter::install(harness.state);
    let plain = EventsMod::build("plain", &[]);
    harness.install_mod("events", "events", &plain, "events.dll", 3);
    harness.install_mod("echo", "echo", &EchoMod::build("plain", &[]), "echo.dll", 2);
    let scan = ModRegistry::new(ModRegistry::MAX_MODS).scan(&harness.mods()).unwrap();
    let reports = ModLoader::new(harness.state).load_all(&scan.mods);
    assert!(reports.iter().all(|report| report.is_ok()), "{reports:?}");
    assert_eq!(reports[HOLDER_INDEX].id, HOLDER);
    // SAFETY: the loader's tables live for the process.
    let services = unsafe { AmmlApi::services(harness.state.api()) }.unwrap();
    // SAFETY: as above.
    let render = unsafe { AmmlServices::render(services) }.unwrap();
    TABLE.store(render.expose_provenance(), Ordering::SeqCst);
    harness
}

fn biome_tint(biome: &str) -> AmmlBiomeTint {
    AmmlBiomeTint {
        size: AmmlBiomeTint::SIZE_V1,
        color: [255, 128, 0],
        lines: AmmlBiomeTint::LINES_FLAT,
        line_color: [255; 3],
        biome: AmmlStr::from_str(biome),
    }
}

fn set_tint(module: &str, tint: Option<&AmmlBiomeTint>) -> AmmlStatus {
    let set = table().set_biome_tint.unwrap();
    // SAFETY: the table is live; the module id, the tint and its name live for the call.
    unsafe { set(AmmlStr::from_str(module), tint.map_or(std::ptr::null(), std::ptr::from_ref)) }
}

// A frame, then a joined world whose local player is the stand-in player.
fn join_tinting() {
    SessionGame::start_join(&CLIENT_A, [0; 7]);
    ClientGame::frame();
    ClientGame::update(&GAME_CLIENT_A);
    ClientGame::set_player(ActorGame::player());
    ClientGame::update(&GAME_CLIENT_A);
}

fn render_frames(count: usize) {
    for _ in 0..count {
        TintGame::render_frame(POSITION);
    }
}

// The colour of the first vertex of a block of the lush biome that a chunk build draws now.
fn built_colour() -> u32 {
    TintGame::run(&[Step::Cube(ChunkKind::Stone, [2, 40, 2])]);
    TintGame::quads()[0].colors[0]
}

#[test]
fn a_second_mod_is_refused() {
    let _harness = start_tinting();
    join_tinting();

    assert_eq!(set_tint(HOLDER, Some(&biome_tint(TintGame::LUSH))), AmmlStatus::OK);
    assert_eq!(set_tint(OTHER_MOD, Some(&biome_tint("minecraft:plains"))), AmmlStatus::REFUSED);
    // A clear by the mod that holds nothing does nothing.
    assert_eq!(set_tint(OTHER_MOD, None), AmmlStatus::OK);

    assert_eq!(built_colour(), TINTED);
}

#[test]
fn a_tint_rebuilds_the_world_around_the_camera_one_batch_each_frame() {
    let _harness = start_tinting();
    join_tinting();
    render_frames(1);
    assert!(TintGame::marks().is_empty());

    assert_eq!(set_tint(HOLDER, Some(&biome_tint(TintGame::LUSH))), AmmlStatus::OK);
    render_frames(1);

    assert_eq!(TintGame::marks().len(), RebuildQueue::BATCH);
    // The camera is in chunk (0, -1); its column is the first.
    assert_eq!(TintGame::marks()[0], ([0, -64, -16], [15, 319, -1]));
    render_frames(REBUILD_FRAMES);
    assert_eq!(TintGame::marks().len(), COLUMNS);
}

#[test]
fn the_same_tint_starts_no_rebuild() {
    let _harness = start_tinting();
    join_tinting();
    assert_eq!(set_tint(HOLDER, Some(&biome_tint(TintGame::LUSH))), AmmlStatus::OK);
    render_frames(REBUILD_FRAMES);
    TintGame::clear_marks();

    assert_eq!(set_tint(HOLDER, Some(&biome_tint(TintGame::LUSH))), AmmlStatus::OK);
    render_frames(2);

    assert!(TintGame::marks().is_empty());
}

#[test]
fn another_line_color_of_the_same_tint_builds_the_world_again() {
    let _harness = start_tinting();
    join_tinting();
    assert_eq!(set_tint(HOLDER, Some(&biome_tint(TintGame::LUSH))), AmmlStatus::OK);
    render_frames(REBUILD_FRAMES);
    TintGame::clear_marks();

    let other = AmmlBiomeTint { line_color: [0, 0, 0], ..biome_tint(TintGame::LUSH) };
    assert_eq!(set_tint(HOLDER, Some(&other)), AmmlStatus::OK);
    render_frames(1);

    assert_eq!(TintGame::marks().len(), RebuildQueue::BATCH);
}

#[test]
fn a_new_line_texture_starts_the_rebuild_again() {
    let _harness = start_tinting();
    join_tinting();
    assert_eq!(set_tint(HOLDER, Some(&biome_tint(TintGame::LUSH))), AmmlStatus::OK);
    render_frames(REBUILD_FRAMES);
    TintGame::clear_marks();

    BiomeTintAdapter::with((), |adapter| {
        (0..BiomeTintAdapter::SOLID_FRAMES).for_each(|_| adapter.solid_frame(|| Some([0.5, 0.5])));
    });
    render_frames(1);

    assert_eq!(TintGame::marks().len(), RebuildQueue::BATCH);
}

#[test]
fn a_world_leave_keeps_the_tint_and_drops_the_queue() {
    let _harness = start_tinting();
    join_tinting();
    assert_eq!(set_tint(HOLDER, Some(&biome_tint(TintGame::LUSH))), AmmlStatus::OK);
    render_frames(1);
    assert_eq!(TintGame::marks().len(), RebuildQueue::BATCH);
    TintGame::clear_marks();

    SessionGame::exit();
    render_frames(1);
    join_tinting();
    render_frames(2);

    assert!(TintGame::marks().is_empty());
    assert_eq!(built_colour(), TINTED);
}

#[test]
fn a_disabled_mod_loses_its_tint() {
    let harness = start_tinting();
    let enabled = ModLoader::new(harness.state).enable_all();
    assert!(enabled.iter().all(|report| report.is_ok()), "{enabled:?}");
    join_tinting();
    assert_eq!(set_tint(HOLDER, Some(&biome_tint(TintGame::LUSH))), AmmlStatus::OK);
    render_frames(REBUILD_FRAMES);
    TintGame::clear_marks();

    ModLoader::new(harness.state).disable_one(HOLDER_INDEX);
    render_frames(1);

    assert_eq!(TintGame::marks().len(), RebuildQueue::BATCH);
    assert_eq!(built_colour(), TintGame::COLOR);
    assert_eq!(set_tint(HOLDER, Some(&biome_tint(TintGame::LUSH))), AmmlStatus::REFUSED);
    assert_eq!(set_tint(OTHER_MOD, Some(&biome_tint(TintGame::LUSH))), AmmlStatus::OK);
}

#[test]
fn a_tint_the_loader_cannot_take_is_refused() {
    let _harness = start_tinting();
    let lush = biome_tint(TintGame::LUSH);
    assert_eq!(set_tint(HOLDER, Some(&lush)), AmmlStatus::NOT_READY);
    ClientGame::frame();

    let longest = "b".repeat(AmmlBiomeTint::MAX_NAME);
    let too_long = "b".repeat(AmmlBiomeTint::MAX_NAME + 1);
    for bad in [
        biome_tint(""),
        biome_tint(&too_long),
        AmmlBiomeTint { lines: 2, ..lush },
        AmmlBiomeTint { size: AmmlBiomeTint::SIZE_V1 - 8, ..lush },
    ] {
        assert_eq!(set_tint(HOLDER, Some(&bad)), AmmlStatus::INVALID_ARGUMENT, "{bad:?}");
    }
    assert_eq!(set_tint("@nobody/none", Some(&lush)), AmmlStatus::INVALID_ARGUMENT);
    assert_eq!(set_tint(HOLDER, Some(&biome_tint(&longest))), AmmlStatus::OK);
    assert_eq!(set_tint(HOLDER, None), AmmlStatus::OK);
    let elsewhere = std::thread::spawn(|| set_tint(HOLDER, None)).join().unwrap();
    assert_eq!(elsewhere, AmmlStatus::REFUSED);
}

#[test]
fn a_biome_tint_logs_each_step_once() {
    let harness = start_tinting();
    join_tinting();
    assert_eq!(set_tint(HOLDER, Some(&biome_tint(TintGame::LUSH))), AmmlStatus::OK);
    render_frames(REBUILD_FRAMES);
    built_colour();
    built_colour();
    assert_eq!(set_tint(HOLDER, None), AmmlStatus::OK);

    let log = LogFile::wait_for(&harness.logs().join("loader.log"), "biome tint cleared");
    let set = format!("biome tint set {{\"biome\":\"minecraft:lush_caves\",\"lines\":\"flat\",\"columns\":{COLUMNS}}}");
    assert!(log.contains(&set), "{log}");
    let done = format!("biome tint rebuild done {{\"frames\":{REBUILD_FRAMES}}}");
    assert!(log.contains(&done), "{log}");
    assert_eq!(log.matches("biome tint first block").count(), 1, "{log}");
}

fn device_reset() {
    BiomeTintAdapter::with((), BiomeTintAdapter::device_reset);
}

#[test]
fn a_device_reset_starts_the_unfinished_rebuild_of_a_cleared_tint_again() {
    let _harness = start_tinting();
    join_tinting();
    assert_eq!(set_tint(HOLDER, Some(&biome_tint(TintGame::LUSH))), AmmlStatus::OK);
    render_frames(REBUILD_FRAMES);
    assert_eq!(set_tint(HOLDER, None), AmmlStatus::OK);
    render_frames(1);
    TintGame::clear_marks();

    device_reset();
    render_frames(REBUILD_FRAMES);

    assert_eq!(TintGame::marks().len(), COLUMNS);
}

#[test]
fn a_device_reset_after_a_finished_rebuild_starts_none() {
    let _harness = start_tinting();
    join_tinting();
    assert_eq!(set_tint(HOLDER, Some(&biome_tint(TintGame::LUSH))), AmmlStatus::OK);
    render_frames(REBUILD_FRAMES);
    assert_eq!(set_tint(HOLDER, None), AmmlStatus::OK);
    render_frames(REBUILD_FRAMES);
    TintGame::clear_marks();

    device_reset();
    render_frames(2);

    assert!(TintGame::marks().is_empty());
}

#[test]
fn a_mod_disabled_while_a_rebuild_runs_gets_it_started_again() {
    let harness = start_tinting();
    let enabled = ModLoader::new(harness.state).enable_all();
    assert!(enabled.iter().all(|report| report.is_ok()), "{enabled:?}");
    join_tinting();
    assert_eq!(set_tint(HOLDER, Some(&biome_tint(TintGame::LUSH))), AmmlStatus::OK);
    render_frames(3);
    TintGame::clear_marks();

    ModLoader::new(harness.state).disable_one(HOLDER_INDEX);
    render_frames(REBUILD_FRAMES);

    // Every column again, from the camera outwards.
    assert_eq!(TintGame::marks().len(), COLUMNS);
    assert_eq!(TintGame::marks()[0], ([0, -64, -16], [15, 319, -1]));
    render_frames(1);
    assert_eq!(TintGame::marks().len(), COLUMNS);
}

#[test]
fn a_rebuild_with_no_view_at_the_camera_waits_for_a_later_frame() {
    let _harness = start_tinting();
    join_tinting();
    assert_eq!(set_tint(HOLDER, Some(&biome_tint(TintGame::LUSH))), AmmlStatus::OK);

    TintGame::render_frame_without_view(POSITION);
    TintGame::render_frame_without_view(POSITION);
    assert!(TintGame::marks().is_empty());
    render_frames(1);

    assert_eq!(TintGame::marks().len(), RebuildQueue::BATCH);
}

// A camera far from the player: chunk (125, -1), no column in common with the square of the player.
const FAR_CAMERA: [f32; 3] = [2000.5, 70.0, -3.25];

#[test]
fn a_tint_set_with_the_camera_far_from_the_player_rebuilds_around_both() {
    let _harness = start_tinting();
    join_tinting();
    assert_eq!(set_tint(HOLDER, Some(&biome_tint(TintGame::LUSH))), AmmlStatus::OK);

    (0..2 * REBUILD_FRAMES).for_each(|_| TintGame::render_frame(FAR_CAMERA));

    let marks = TintGame::marks();
    assert_eq!(marks.len(), 2 * COLUMNS);
    // The camera's column is the first; the column of the player (chunk (0, -1)) is among the rest.
    assert_eq!(marks[0], ([2000, -64, -16], [2015, 319, -1]));
    assert!(marks.contains(&([0, -64, -16], [15, 319, -1])));
}

#[test]
fn a_rebuild_with_no_view_for_a_second_starts_at_the_player() {
    let _harness = start_tinting();
    join_tinting();
    assert_eq!(set_tint(HOLDER, Some(&biome_tint(TintGame::LUSH))), AmmlStatus::OK);

    (0..BiomeTintAdapter::SOLID_FRAMES).for_each(|_| TintGame::render_frame_without_view(FAR_CAMERA));
    assert!(TintGame::marks().is_empty());
    TintGame::render_frame_without_view(FAR_CAMERA);

    assert_eq!(TintGame::marks()[0], ([0, -64, -16], [15, 319, -1]));
}

// The camera `chunks` further along x than `POSITION`.
fn frame_at(chunks: usize) {
    let [x, y, z] = POSITION;
    TintGame::render_frame([x + 16.0 * chunks as f32, y, z]);
}

#[test]
fn the_columns_that_come_near_the_camera_are_built_again_for_their_lines() {
    let _harness = start_tinting();
    join_tinting();
    assert_eq!(set_tint(HOLDER, Some(&biome_tint(TintGame::LUSH))), AmmlStatus::OK);
    render_frames(REBUILD_FRAMES);
    TintGame::clear_marks();

    // One chunk is within the slack.
    frame_at(1);
    assert!(TintGame::marks().is_empty());
    frame_at(2);
    frame_at(2);

    let marks = TintGame::marks();
    let (slack, side) = (TintRange::SLACK as usize, 2 * TintRange::RADIUS as usize + 1);
    assert_eq!(marks.len(), slack * side);
    let from = 16 * TintRange::RADIUS as i32;
    assert!(marks.iter().all(|(low, _)| low[0] > from && low[0] <= from + 16 * slack as i32), "{marks:?}");
}

#[test]
fn a_block_far_from_the_camera_gets_the_tint_and_no_lines() {
    let _harness = start_tinting();
    join_tinting();
    assert_eq!(set_tint(HOLDER, Some(&biome_tint(TintGame::LUSH))), AmmlStatus::OK);
    BiomeTintAdapter::with((), |adapter| adapter.solid_frame(|| Some([0.5, 0.5])));
    let near = TintRange::RADIUS as usize;
    frame_at(near);
    assert_eq!(built_colour(), TINTED);
    let quads = TintGame::quads().len();

    frame_at(near + TintRange::SLACK as usize);

    assert_eq!(built_colour(), TINTED);
    // The quads of the block alone, and before that its lines too.
    assert_eq!(TintGame::quads().len(), 6);
    assert_eq!(quads, 6 + 24);
}

#[test]
fn a_moving_camera_builds_nothing_again_without_a_tint() {
    let _harness = start_tinting();
    join_tinting();
    assert_eq!(set_tint(HOLDER, Some(&biome_tint(TintGame::LUSH))), AmmlStatus::OK);
    render_frames(REBUILD_FRAMES);
    assert_eq!(set_tint(HOLDER, None), AmmlStatus::OK);
    render_frames(REBUILD_FRAMES);
    TintGame::clear_marks();

    frame_at(4);
    frame_at(8);

    assert!(TintGame::marks().is_empty());
}

// The most times a refused rebuild is asked for again.
const REFUSED_RETRIES: usize = 5;

fn refused_frames(count: usize) {
    (0..count).for_each(|_| TintGame::render_frame_without_coordinator(POSITION));
}

#[test]
fn a_refused_rebuild_is_asked_for_again() {
    let harness = start_tinting();
    join_tinting();
    assert_eq!(set_tint(HOLDER, Some(&biome_tint(TintGame::LUSH))), AmmlStatus::OK);

    refused_frames(REFUSED_RETRIES);
    render_frames(REBUILD_FRAMES);

    assert_eq!(TintGame::marks().len(), COLUMNS);
    let log = LogFile::wait_for(&harness.logs().join("loader.log"), "biome tint rebuild done");
    assert!(!log.contains("biome tint rebuild refused"), "{log}");
}

#[test]
fn a_rebuild_refused_too_often_stops_with_one_warning() {
    let harness = start_tinting();
    join_tinting();
    assert_eq!(set_tint(HOLDER, Some(&biome_tint(TintGame::LUSH))), AmmlStatus::OK);

    refused_frames(REFUSED_RETRIES + 3);
    render_frames(2);
    assert!(TintGame::marks().is_empty());

    // The next request has its own tries.
    assert_eq!(set_tint(HOLDER, Some(&biome_tint("minecraft:plains"))), AmmlStatus::OK);
    refused_frames(1);
    render_frames(1);
    assert_eq!(TintGame::marks().len(), RebuildQueue::BATCH);
    assert_eq!(set_tint(HOLDER, None), AmmlStatus::OK);

    let log = LogFile::wait_for(&harness.logs().join("loader.log"), "biome tint cleared");
    assert_eq!(log.matches("biome tint rebuild refused").count(), 1, "{log}");
}

#[test]
fn a_set_during_the_camera_wait_starts_the_wait_again() {
    let _harness = start_tinting();
    join_tinting();
    let wait = |count: u32| (0..count).for_each(|_| TintGame::render_frame_without_view(POSITION));
    assert_eq!(set_tint(HOLDER, Some(&biome_tint(TintGame::LUSH))), AmmlStatus::OK);
    wait(BiomeTintAdapter::SOLID_FRAMES - 1);

    assert_eq!(set_tint(HOLDER, Some(&biome_tint("minecraft:plains"))), AmmlStatus::OK);
    wait(BiomeTintAdapter::SOLID_FRAMES);
    assert!(TintGame::marks().is_empty());
    wait(1);

    assert_eq!(TintGame::marks().len(), RebuildQueue::BATCH);
}

#[test]
fn a_line_texture_that_cannot_be_read_is_logged_once_for_each_set() {
    let harness = start_tinting();
    join_tinting();
    assert_eq!(set_tint(HOLDER, Some(&biome_tint(TintGame::LUSH))), AmmlStatus::OK);
    // No block mesher is installed here, so each read gives nothing.
    render_frames(2 * BiomeTintAdapter::SOLID_FRAMES as usize + 1);
    assert_eq!(set_tint(HOLDER, Some(&biome_tint("minecraft:plains"))), AmmlStatus::OK);
    render_frames(1);
    assert_eq!(set_tint(HOLDER, None), AmmlStatus::OK);
    render_frames(1);

    let log = LogFile::wait_for(&harness.logs().join("loader.log"), "biome tint cleared");
    let line = "biome tint lines not available {\"area\":\"render.biome_tint\"}";
    assert_eq!(log.matches(line).count(), 2, "{log}");
}
