use std::time::{Duration, Instant};

use amml::{
    ActorAdapter, BiomeTintAdapter, BiomeTintDetours, BlockMesher, BlockReadAdapter, ClientAdapter, MeshBuilder,
    MeshCalls, SessionAdapter, TintCost, WorldAdapter,
};
use amml_abi::AmmlStatus;
use amml_data::{EntryKind, Resolved};
use amml_runtime::{BiomeTint, TintLines};

use crate::support::{
    ActorGame, CLIENT_A, ChunkKind, ClientGame, GAME_CLIENT_A, Harness, LogFile, MeshGame, Quad, SessionGame, Step,
    TintGame,
};

const OWNER: usize = 0;
// The colour of the stand-in blocks multiplied by the tint of `tint`: red kept, green halved, blue gone.
const TINTED: u32 = 0xFF00_4080;
const WHITE: u32 = 0xFFFF_FFFF;
const SOLID: [f32; 2] = [0.625, 0.25];
const BLOCK: [i32; 3] = [2, 40, 2];

fn tint(biome: &str, lines: TintLines) -> BiomeTint {
    BiomeTint { biome: biome.to_string(), color: [255, 128, 0], lines }
}

// The adapter over the stand-ins, with the game entries `without` left out.
fn start_without(without: &[&str]) -> Harness {
    let harness = Harness::start_with_entries(&TintGame::entries(without));
    SessionAdapter::install(harness.state);
    ClientAdapter::install(harness.state);
    ActorAdapter::install(harness.state);
    WorldAdapter::install(harness.state);
    BlockReadAdapter::install(harness.state);
    BiomeTintAdapter::install(harness.state);
    harness
}

fn set(owner: usize, tint: Option<BiomeTint>) -> Result<(), AmmlStatus> {
    BiomeTintAdapter::with(Err(AmmlStatus::NOT_AVAILABLE), |adapter| adapter.set(owner, tint))
}

fn solid_texture() {
    BiomeTintAdapter::with((), |adapter| adapter.solid_frame(|| Some(SOLID)));
}

// The adapter with a tint of the lush biome.
fn start(lines: TintLines) -> Harness {
    let harness = start_without(&[]);
    set(OWNER, Some(tint(TintGame::LUSH, lines))).unwrap();
    harness
}

// What the stand-in game builds with no loader work, as one cube.
fn assert_games_own(quads: &[Quad]) {
    for quad in quads {
        assert_eq!(quad.colors, [TintGame::COLOR; 4]);
        assert_eq!(quad.texture, TintGame::TEXTURE);
        assert_eq!(quad.light, [TintGame::LIGHT; 4]);
    }
}

fn lines(quads: &[Quad]) -> Vec<&Quad> {
    quads.iter().filter(|quad| quad.colors == [WHITE; 4] && quad.is_shown()).collect()
}

#[test]
fn a_block_of_the_biome_is_tinted() {
    let harness = start(TintLines::Flat);
    assert!(harness.state.areas().is_available(BiomeTintAdapter::AREA, 1));

    TintGame::run(&[Step::Cube(ChunkKind::Stone, BLOCK)]);

    let quads = TintGame::quads();
    assert_eq!(quads.len(), 6);
    for quad in &quads {
        assert_eq!(quad.colors, [TINTED; 4]);
        assert_eq!(quad.texture, TintGame::TEXTURE);
        assert_eq!(quad.light, [TintGame::LIGHT; 4]);
    }
    assert_eq!(TintGame::builds(), [TintGame::BUILD_ARGS]);
}

#[test]
fn a_whole_cube_gets_a_line_on_each_edge_of_each_face() {
    let _harness = start(TintLines::Flat);
    solid_texture();

    TintGame::run(&[Step::Cube(ChunkKind::Stone, BLOCK)]);

    let quads = TintGame::quads();
    // The block, then the game's own copy of it for each of the four edges.
    assert_eq!(TintGame::cube_calls(), 5);
    assert_eq!(quads.len(), 30);
    assert!(quads[..6].iter().all(|quad| quad.colors == [TINTED; 4]));
    let lines = lines(&quads);
    assert_eq!(lines.len(), 24);
    for line in &lines {
        assert_eq!(line.texture, [SOLID; 4]);
        assert_eq!(line.light, [[0.97; 2]; 4]);
    }
    // The first face is the top at y 9 in the section; its line lies a little above it.
    assert!(quads[6].positions.iter().all(|corner| (corner[1] - 9.004).abs() < 1e-5), "{:?}", quads[6]);
}

#[test]
fn a_flat_area_has_no_line_between_two_of_its_blocks() {
    let _harness = start(TintLines::Flat);
    solid_texture();
    TintGame::place([3, 40, 2], ChunkKind::Stone);

    TintGame::run(&[Step::Cube(ChunkKind::Stone, BLOCK)]);

    // Four faces touch the neighbour across one edge each.
    assert_eq!(lines(&TintGame::quads()).len(), 20);
    assert_eq!(TintGame::quads().len(), 30);
}

#[test]
fn a_line_stays_where_the_next_block_is_of_another_biome() {
    let _harness = start(TintLines::Flat);
    solid_texture();
    TintGame::place([3, 40, 2], ChunkKind::Stone);
    TintGame::set_other_biome([3, 40, 2]);

    TintGame::run(&[Step::Cube(ChunkKind::Stone, BLOCK)]);

    assert_eq!(lines(&TintGame::quads()).len(), 24);
}

#[test]
fn grid_lines_follow_the_grid() {
    let _harness = start(TintLines::Grid);
    solid_texture();

    TintGame::run(&[Step::Cube(ChunkKind::Stone, [4, 49, 8])]);

    // The block touches the grid at x 4 and z 8 only.
    assert_eq!(lines(&TintGame::quads()).len(), 8);
}

#[test]
fn an_opaque_cube_drawn_in_world_gets_lines() {
    let _harness = start(TintLines::Flat);
    solid_texture();

    TintGame::run(&[Step::World(ChunkKind::Dirt, BLOCK)]);

    assert_eq!(TintGame::world_calls(), 5);
    assert_eq!(lines(&TintGame::quads()).len(), 24);
}

#[test]
fn a_block_of_another_biome_is_unchanged() {
    let _harness = start(TintLines::Flat);
    solid_texture();
    TintGame::set_other_biome(BLOCK);

    TintGame::run(&[Step::Cube(ChunkKind::Stone, BLOCK)]);

    assert_eq!(TintGame::quads().len(), 6);
    assert_games_own(&TintGame::quads());
    assert_eq!(TintGame::cube_calls(), 1);
}

#[test]
fn a_new_tint_replaces_what_was_learned_of_a_biome() {
    let _harness = start(TintLines::Flat);
    TintGame::set_other_biome([3, 40, 2]);
    let steps = [Step::Cube(ChunkKind::Stone, BLOCK), Step::Cube(ChunkKind::Stone, [3, 40, 2])];
    TintGame::run(&steps);
    assert_eq!(TintGame::quads()[0].colors, [TINTED; 4]);
    assert_eq!(TintGame::quads()[6].colors, [TintGame::COLOR; 4]);

    set(OWNER, Some(tint("minecraft:plains", TintLines::Flat))).unwrap();
    TintGame::run(&steps);

    assert_eq!(TintGame::quads()[0].colors, [TintGame::COLOR; 4]);
    assert_eq!(TintGame::quads()[6].colors, [TINTED; 4]);
}

#[test]
fn water_is_unchanged() {
    let _harness = start(TintLines::Flat);
    solid_texture();

    TintGame::run(&[Step::World(ChunkKind::Water, BLOCK)]);

    assert_eq!(TintGame::quads().len(), 6);
    assert_games_own(&TintGame::quads());
    assert_eq!(TintGame::world_calls(), 1);
}

#[test]
fn a_plant_gets_the_tint_and_no_lines() {
    let _harness = start(TintLines::Flat);
    solid_texture();

    TintGame::run(&[Step::World(ChunkKind::Flower, BLOCK)]);

    let quads = TintGame::quads();
    assert_eq!(quads.len(), 2);
    assert!(quads.iter().all(|quad| quad.colors == [TINTED; 4]));
    assert_eq!(TintGame::world_calls(), 1);
}

#[test]
fn a_partial_block_gets_no_line_on_its_whole_side() {
    let _harness = start(TintLines::Flat);
    solid_texture();

    TintGame::run(&[Step::World(ChunkKind::Slab, BLOCK)]);

    let quads = TintGame::quads();
    assert_eq!(quads.len(), 6);
    assert!(quads.iter().all(|quad| quad.colors == [TINTED; 4]));
    assert_eq!(TintGame::world_calls(), 1);
}

#[test]
fn without_a_solid_texture_there_are_no_lines() {
    let _harness = start(TintLines::Flat);
    BiomeTintAdapter::with((), |adapter| adapter.solid_frame(|| None));

    TintGame::run(&[Step::Cube(ChunkKind::Stone, BLOCK)]);

    assert_eq!(TintGame::quads().len(), 6);
    assert_eq!(TintGame::quads()[0].colors, [TINTED; 4]);
    assert_eq!(TintGame::cube_calls(), 1);
}

#[test]
fn a_ghost_block_outside_a_section_is_unchanged() {
    let _harness = start(TintLines::Flat);
    solid_texture();
    assert_eq!(TintGame::cube_alone(ChunkKind::Stone, BLOCK), TintGame::CUBE_RESULT);
    assert_games_own(&TintGame::quads());

    // A build before it leaves no section behind.
    TintGame::run(&[Step::Cube(ChunkKind::Stone, BLOCK)]);
    TintGame::clear_calls();
    assert_eq!(TintGame::cube_alone(ChunkKind::Stone, BLOCK), TintGame::CUBE_RESULT);

    assert_eq!(TintGame::quads().len(), 6);
    assert_games_own(&TintGame::quads());
    assert_eq!(TintGame::cube_calls(), 1);
}

#[test]
fn a_build_inside_a_build_keeps_the_outer_one() {
    let _harness = start(TintLines::Flat);

    TintGame::run(&[
        Step::Cube(ChunkKind::Stone, BLOCK),
        Step::Nested(vec![Step::Cube(ChunkKind::Stone, [2, 41, 2])]),
        Step::Cube(ChunkKind::Stone, [2, 42, 2]),
    ]);

    let quads = TintGame::quads();
    assert_eq!(quads.len(), 18);
    assert!(quads.iter().all(|quad| quad.colors == [TINTED; 4]));
    // One search for each of the two builds: the outer one kept its chunk over the inner one.
    assert_eq!(TintGame::chunk_calls(), [(0, 0), (0, 0)]);
}

#[test]
fn the_chunk_is_searched_once_for_a_column_and_again_in_the_next_build() {
    let _harness = start(TintLines::Flat);
    let steps = [Step::Cube(ChunkKind::Stone, BLOCK), Step::Cube(ChunkKind::Stone, [2, 41, 2])];

    TintGame::run(&steps);
    assert_eq!(TintGame::chunk_calls(), [(0, 0)]);
    TintGame::run(&steps);

    assert_eq!(TintGame::chunk_calls(), [(0, 0), (0, 0)]);
}

#[test]
fn a_panic_gives_the_games_own_mesh() {
    let harness = start(TintLines::Flat);
    solid_texture();

    // The block next to this one has no x coordinate, so the search for the neighbour panics.
    TintGame::run(&[Step::Cube(ChunkKind::Stone, [i32::MAX, 40, 2])]);

    assert_eq!(TintGame::quads().len(), 6);
    assert_games_own(&TintGame::quads());
    assert_eq!(TintGame::cube_calls(), 1);
    let log = LogFile::wait_for(&harness.logs().join("loader.log"), "a panic was stopped");
    assert!(log.contains("a panic was stopped"), "{log}");

    // The same thread still paints the next build.
    TintGame::run(&[Step::Cube(ChunkKind::Stone, BLOCK)]);
    assert_eq!(TintGame::quads()[0].colors, [TINTED; 4]);
}

#[test]
fn only_the_mod_that_holds_the_tint_changes_it() {
    let _harness = start(TintLines::Flat);
    let other = OWNER + 1;

    assert_eq!(set(other, Some(tint("minecraft:plains", TintLines::Grid))), Err(AmmlStatus::REFUSED));
    // A clear by a mod that holds nothing does nothing.
    assert_eq!(set(other, None), Ok(()));
    TintGame::run(&[Step::Cube(ChunkKind::Stone, BLOCK)]);
    assert_eq!(TintGame::quads()[0].colors, [TINTED; 4]);

    assert_eq!(set(OWNER, None), Ok(()));
    TintGame::clear_calls();
    TintGame::run(&[Step::Cube(ChunkKind::Stone, BLOCK)]);
    assert_games_own(&TintGame::quads());
    assert_eq!(TintGame::chunk_calls(), []);
    assert_eq!(set(other, Some(tint(TintGame::LUSH, TintLines::Grid))), Ok(()));
}

#[test]
fn with_an_entry_missing_the_area_is_not_offered_and_nothing_is_painted() {
    let harness = start_without(&["Block.mIsOpaqueCube"]);
    assert!(!harness.state.areas().is_available(BiomeTintAdapter::AREA, 1));
    assert_eq!(set(OWNER, Some(tint(TintGame::LUSH, TintLines::Flat))), Err(AmmlStatus::NOT_AVAILABLE));

    TintGame::run(&[Step::Cube(ChunkKind::Stone, BLOCK)]);

    assert_games_own(&TintGame::quads());
}

#[test]
fn a_change_of_the_solid_texture_is_told_once() {
    let _harness = start(TintLines::Flat);
    BiomeTintAdapter::with((), |adapter| {
        let mut reads = 0;
        let mut frames = |count: u32, uv: Option<[f32; 2]>| {
            for _ in 0..count {
                adapter.solid_frame(|| {
                    reads += 1;
                    uv
                });
            }
            reads
        };
        assert!(!adapter.solid_changed());
        // The first frame reads; the next read is about a second later.
        assert_eq!(frames(BiomeTintAdapter::SOLID_FRAMES, Some(SOLID)), 1);
        assert!(adapter.solid_changed());
        assert!(!adapter.solid_changed());

        assert_eq!(frames(BiomeTintAdapter::SOLID_FRAMES, Some(SOLID)), 2);
        assert!(!adapter.solid_changed());

        // A read that fails keeps the last texture.
        assert_eq!(frames(BiomeTintAdapter::SOLID_FRAMES, None), 3);
        assert!(!adapter.solid_changed());

        assert_eq!(frames(BiomeTintAdapter::SOLID_FRAMES, Some([0.5, 0.5])), 4);
        assert!(adapter.solid_changed());
    });
}

#[test]
fn the_solid_texture_is_the_middle_of_the_first_quad_of_white_concrete() {
    let harness = start_without(&[]);
    let mesher = BlockMesher::new(harness.state).unwrap();
    let builder = MeshBuilder::new(MeshCalls::new(harness.state).unwrap());
    let screen = MeshGame::screen();

    // SAFETY: the stand-in screen context, block source and heap, on this thread.
    let uv = unsafe { mesher.solid_uv(&builder, screen, ActorGame::block_source(), 1, &TintGame::heap()) };

    let uv = uv.unwrap();
    assert!((uv[0] - 0.2).abs() < 1e-6 && (uv[1] - 0.3).abs() < 1e-6, "{uv:?}");
    // The list was dropped, so the next one opens.
    // SAFETY: as above.
    let list = unsafe { builder.open(screen, 4) }.unwrap();
    // SAFETY: the list is open.
    unsafe { builder.abandon(list) };
}

#[test]
fn the_cost_line_gives_the_calls_the_hits_and_the_sampled_times() {
    let harness = Harness::start_with_entries(&[]);
    let off = TintCost::new(false);
    assert!(off.start_block().is_none());
    let cost = TintCost::new(true);
    let now = Instant::now();
    assert!(!cost.log_due(now));

    let sampled = (0..128).filter(|_| cost.start_block().is_some()).count();
    cost.note_hit();
    cost.note_lines(&[0b0101, 0b1111, 0]);
    cost.note_timed(Duration::from_nanos(200), Duration::from_nanos(100), false);
    cost.note_timed(Duration::from_nanos(400), Duration::from_nanos(900), true);

    assert_eq!(sampled, 2);
    assert!(!cost.log_due(now + Duration::from_secs(9)));
    assert!(cost.log_due(now + TintCost::MIN_SPAN));
    let log = LogFile::wait_for(&harness.logs().join("loader.log"), "biome tint cost");
    let line = log.lines().find(|line| line.contains("biome tint cost")).unwrap();
    for field in ["\"calls\":128", "\"hits\":1", "\"miss_ns\":100", "\"game_ns\":300", "\"hit_ns\":900", "\"lines\":6"]
    {
        assert!(line.contains(field), "{line}");
    }
}

#[test]
fn a_world_leave_drops_what_was_learned_of_a_biome() {
    let harness = start(TintLines::Flat);
    let join = || {
        SessionGame::start_join(&CLIENT_A, [0; 7]);
        ClientGame::frame();
        ClientGame::update(&GAME_CLIENT_A);
        ClientGame::set_player(ActorGame::player());
        ClientGame::update(&GAME_CLIENT_A);
        assert_ne!(harness.state.events().gate().epoch().0, 0);
    };
    join();
    TintGame::run(&[Step::Cube(ChunkKind::Stone, BLOCK)]);
    assert_eq!(TintGame::quads()[0].colors, [TINTED; 4]);

    // The next world gives another biome the same id.
    SessionGame::exit();
    TintGame::rename_lush("minecraft:custom_biome");
    join();
    TintGame::run(&[Step::Cube(ChunkKind::Stone, BLOCK)]);

    assert_eq!(TintGame::quads()[0].colors, [TintGame::COLOR; 4]);
}

#[test]
fn with_a_hook_refused_the_tint_is_not_available() {
    // The build resolves to the loader's own detour, which the hook engine refuses to hook.
    let mut entries = TintGame::entries(&[]);
    let detour = BiomeTintDetours::build_hook().detour.addr() as u64 - Harness::BASE;
    entries.retain(|(name, _)| *name != BiomeTintDetours::BUILD);
    entries.push((BiomeTintDetours::BUILD, Resolved { kind: EntryKind::Function, value: detour, recipes_agreeing: 2 }));
    let harness = Harness::start_with_entries(&entries);
    SessionAdapter::install(harness.state);
    ClientAdapter::install(harness.state);
    ActorAdapter::install(harness.state);
    WorldAdapter::install(harness.state);
    BlockReadAdapter::install(harness.state);
    BiomeTintAdapter::install(harness.state);

    assert!(!harness.state.areas().is_available(BiomeTintAdapter::AREA, 1));
    assert_eq!(set(OWNER, Some(tint(TintGame::LUSH, TintLines::Flat))), Err(AmmlStatus::NOT_AVAILABLE));
    assert_eq!(set(OWNER, None), Err(AmmlStatus::NOT_AVAILABLE));
}
