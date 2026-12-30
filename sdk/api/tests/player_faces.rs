use std::num::NonZeroU64;
use std::sync::atomic::{AtomicUsize, Ordering};

use amml_api::testing::FakeGame;
use amml_api::{ActorUniqueId, ApiError, FaceProvider, FaceRead, FaceRevision, PlayerFaces, PlayerFacesTable};

const FACE: ActorUniqueId = ActorUniqueId(1);
const NO_FACE: ActorUniqueId = ActorUniqueId(2);
const OFF: ActorUniqueId = ActorUniqueId(3);

static CALLS: AtomicUsize = AtomicUsize::new(0);

// One face for `FACE` at revision 7, filled with the byte 9.
struct OneFace;

impl OneFace {
    fn revision() -> FaceRevision {
        FaceRevision(NonZeroU64::MIN.saturating_add(6))
    }
}

impl FaceProvider for OneFace {
    fn face(actor: ActorUniqueId, known: Option<FaceRevision>, out: &mut [u8; PlayerFaces::BYTES]) -> FaceRead {
        CALLS.fetch_add(1, Ordering::Relaxed);
        match actor {
            FACE if known == Some(Self::revision()) => FaceRead::Unchanged,
            FACE => {
                out.fill(9);
                FaceRead::Copied(Self::revision())
            }
            NO_FACE => FaceRead::NoFace,
            _ => FaceRead::Off,
        }
    }
}

struct Panics;

impl FaceProvider for Panics {
    fn face(_: ActorUniqueId, _: Option<FaceRevision>, _: &mut [u8; PlayerFaces::BYTES]) -> FaceRead {
        panic!("provider failed");
    }
}

static ONE_FACE: PlayerFacesTable = PlayerFacesTable::of::<OneFace>();
static PANICS: PlayerFacesTable = PlayerFacesTable::of::<Panics>();
static UNKNOWN_STATUS: PlayerFacesTable =
    PlayerFacesTable { size: std::mem::size_of::<PlayerFacesTable>() as u32, version: 0, read: unknown_status };

extern "C" fn unknown_status(_: i64, _: u64, _: *mut u8, _: usize, _: *mut u64) -> u32 {
    99
}

static BARE_COPY: PlayerFacesTable =
    PlayerFacesTable { size: std::mem::size_of::<PlayerFacesTable>() as u32, version: 0, read: bare_copy };

// Says it copied a face and gives no revision.
extern "C" fn bare_copy(_: i64, _: u64, _: *mut u8, _: usize, _: *mut u64) -> u32 {
    0
}

static BARE_UNCHANGED: PlayerFacesTable =
    PlayerFacesTable { size: std::mem::size_of::<PlayerFacesTable>() as u32, version: 0, read: bare_unchanged };

extern "C" fn bare_unchanged(_: i64, _: u64, _: *mut u8, _: usize, _: *mut u64) -> u32 {
    1
}

struct Consumer;

impl Consumer {
    // Provides `table` and asks for the faces as a consumer does.
    fn of(fake: &FakeGame, table: &'static PlayerFacesTable) -> PlayerFaces {
        let ctx = fake.ctx();
        ctx.registry().provide(table).unwrap();
        PlayerFaces::require(&ctx.registry()).unwrap()
    }
}

#[test]
fn each_answer_of_the_provider_reaches_the_consumer() {
    let fake = FakeGame::new();
    let faces = Consumer::of(&fake, &ONE_FACE);
    let mut pixels = [0; PlayerFaces::BYTES];

    assert_eq!(faces.read(FACE, None, &mut pixels), FaceRead::Copied(OneFace::revision()));
    assert_eq!(pixels, [9; PlayerFaces::BYTES]);

    pixels.fill(0);
    assert_eq!(faces.read(FACE, Some(OneFace::revision()), &mut pixels), FaceRead::Unchanged);
    assert_eq!(faces.read(NO_FACE, None, &mut pixels), FaceRead::NoFace);
    assert_eq!(faces.read(OFF, None, &mut pixels), FaceRead::Off);
    assert_eq!(pixels, [0; PlayerFaces::BYTES]);

    let older = FaceRevision(NonZeroU64::MIN);
    assert_eq!(faces.read(FACE, Some(older), &mut pixels), FaceRead::Copied(OneFace::revision()));
}

#[test]
fn a_short_buffer_is_refused_and_not_written() {
    let mut pixels = [0u8; PlayerFaces::BYTES];
    let mut revision = 0u64;

    // SAFETY: `pixels` holds more than the length passed and `revision` is a live local.
    #[allow(unsafe_code)]
    let status = unsafe { (ONE_FACE.read)(FACE.0, 0, pixels.as_mut_ptr(), PlayerFaces::BYTES - 1, &mut revision) };

    assert_eq!(status, 3);
    assert_eq!(pixels, [0; PlayerFaces::BYTES]);
    assert_eq!(revision, 0);
    assert_eq!(CALLS.load(Ordering::Relaxed), 0);
}

#[test]
fn a_null_pointer_is_refused() {
    static REACHED: AtomicUsize = AtomicUsize::new(0);
    struct Counted;
    impl FaceProvider for Counted {
        fn face(_: ActorUniqueId, _: Option<FaceRevision>, _: &mut [u8; PlayerFaces::BYTES]) -> FaceRead {
            REACHED.fetch_add(1, Ordering::Relaxed);
            FaceRead::NoFace
        }
    }
    let table = PlayerFacesTable::of::<Counted>();
    let mut pixels = [0u8; PlayerFaces::BYTES];
    let mut revision = 0u64;

    // SAFETY: a null `out` is part of the contract and `revision` is a live local.
    #[allow(unsafe_code)]
    let no_out = unsafe { (table.read)(FACE.0, 0, std::ptr::null_mut(), PlayerFaces::BYTES, &mut revision) };
    // SAFETY: `pixels` holds the length passed and a null `revision` is part of the contract.
    #[allow(unsafe_code)]
    let no_revision = unsafe { (table.read)(FACE.0, 0, pixels.as_mut_ptr(), PlayerFaces::BYTES, std::ptr::null_mut()) };

    assert_eq!((no_out, no_revision), (3, 3));
    assert_eq!(pixels, [0; PlayerFaces::BYTES]);
    assert_eq!(revision, 0);
    assert_eq!(REACHED.load(Ordering::Relaxed), 0);
}

#[test]
fn a_copy_without_a_revision_reads_as_off() {
    let fake = FakeGame::new();
    let faces = Consumer::of(&fake, &BARE_COPY);

    assert_eq!(faces.read(FACE, None, &mut [0; PlayerFaces::BYTES]), FaceRead::Off);
}

#[test]
fn unchanged_with_no_known_revision_reads_as_off() {
    let fake = FakeGame::new();
    let faces = Consumer::of(&fake, &BARE_UNCHANGED);

    assert_eq!(faces.read(FACE, None, &mut [0; PlayerFaces::BYTES]), FaceRead::Off);
    let known = Some(OneFace::revision());
    assert_eq!(faces.read(FACE, known, &mut [0; PlayerFaces::BYTES]), FaceRead::Unchanged);
}

#[test]
fn a_provider_that_panics_reads_as_off() {
    let fake = FakeGame::new();
    let faces = Consumer::of(&fake, &PANICS);

    assert_eq!(faces.read(FACE, None, &mut [0; PlayerFaces::BYTES]), FaceRead::Off);
}

#[test]
fn an_unknown_status_reads_as_off() {
    let fake = FakeGame::new();
    let faces = Consumer::of(&fake, &UNKNOWN_STATUS);

    assert_eq!(faces.read(FACE, None, &mut [0; PlayerFaces::BYTES]), FaceRead::Off);
}

#[test]
fn a_second_provider_is_refused() {
    let fake = FakeGame::new();
    fake.provide_from_another_mod(&ONE_FACE).unwrap();
    let ctx = fake.ctx();

    assert!(matches!(ctx.registry().provide(&PANICS), Err(ApiError::Refused)));
    let faces = PlayerFaces::require(&ctx.registry()).unwrap();
    assert_eq!(faces.read(NO_FACE, None, &mut [0; PlayerFaces::BYTES]), FaceRead::NoFace);
}

#[test]
fn a_read_works_from_another_thread() {
    let fake = FakeGame::new();
    let faces = Consumer::of(&fake, &ONE_FACE);

    let (read, pixels) = std::thread::spawn(move || {
        let mut pixels = [0; PlayerFaces::BYTES];
        (faces.read(FACE, None, &mut pixels), pixels)
    })
    .join()
    .unwrap();

    assert_eq!(read, FaceRead::Copied(OneFace::revision()));
    assert_eq!(pixels, [9; PlayerFaces::BYTES]);
}
