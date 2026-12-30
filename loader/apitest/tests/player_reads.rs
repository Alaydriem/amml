use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use amml_api::amml_abi::ClientTick;
use amml_api::testing::{FakeClient, FakeGame};
use amml_api::{ActorUniqueId, ApiError, Area, HookOrder, Listener, LocatorEntry, Rgba, Vec3};
use amml_apitest::{PlayerReads, PlayerReadsRun, Progress, Step};

// A world with a fake local player; `raise` runs one client tick `after` the start.
struct Session {
    fake: FakeGame,
    now: Arc<Mutex<Instant>>,
    start: Instant,
    _listener: Listener,
}

impl Session {
    fn new(reads: &'static PlayerReads, areas: &[Area], entries: Vec<LocatorEntry>) -> Self {
        Self::with_id(reads, areas, entries, Some(ActorUniqueId(77)))
    }

    fn with_id(
        reads: &'static PlayerReads,
        areas: &[Area],
        entries: Vec<LocatorEntry>,
        unique_id: Option<ActorUniqueId>,
    ) -> Self {
        let fake = FakeGame::new();
        fake.offer::<ClientTick>();
        fake.offer_area(Area::CLIENT_READ);
        for area in areas {
            fake.offer_area(*area);
        }
        fake.set_client(FakeClient { local_player: true, unique_id, locator_bar: entries, ..FakeClient::default() });
        fake.open_gate();
        let start = Instant::now();
        let now = Arc::new(Mutex::new(start));
        let clock = now.clone();
        let ctx = fake.ctx();
        let log = ctx.log();
        let unique_id = ctx.supports(Area::ACTOR_UNIQUE_ID);
        let listener = ctx
            .events()
            .listen::<ClientTick>(HookOrder::NORMAL, move |_, at| {
                reads.client_tick(log, at.client(), unique_id, *clock.lock().unwrap());
            })
            .unwrap();
        Self { fake, now, start, _listener: listener }
    }

    fn raise(&self, after: Duration) {
        *self.now.lock().unwrap() = self.start + after;
        self.fake.raise_with_client(&mut ClientTick { header: FakeGame::header::<ClientTick>() });
    }

    // One tick every half second for `seconds`.
    fn run(&self, seconds: u64) {
        for half in 0..seconds * 2 {
            self.raise(Duration::from_millis(half * 500));
        }
    }

    fn lines(&self, prefix: &str) -> Vec<String> {
        self.fake.logs().into_iter().filter(|line| line.starts_with(prefix)).collect()
    }
}

const BOTH: [Area; 2] = [Area::ACTOR_UNIQUE_ID, Area::ACTOR_LOCATOR_BAR];

#[test]
fn the_reads_log_once_a_second_and_pass_after_ten() {
    static PROGRESS: Progress = Progress::new();
    static READS: PlayerReads = PlayerReads::new(&PROGRESS);
    let entry = LocatorEntry {
        actor: ActorUniqueId(-5),
        position: Vec3 { x: 1.0, y: 2.5, z: -3.0 },
        dimension: 1,
        color: Rgba { r: 1, g: 2, b: 3, a: 255 },
        live: true,
    };
    let session = Session::new(&READS, &BOTH, vec![entry]);
    PROGRESS.set(Step::ClientReads);

    session.run(9);
    assert_eq!(session.lines("info player reads own=").len(), 9);
    assert!(!PROGRESS.seen(Step::PlayerReads));
    session.run(30);

    assert_eq!(session.lines("info player reads own=77 read=ok entries=1").len(), 10);
    let expected = "info locator entry actor=-5 x=1 y=2.5 z=-3 dimension=1 color=#010203ff live=true";
    assert_eq!(session.lines("info locator entry"), vec![expected.to_string(); 10]);
    assert_eq!(session.lines("info player reads ok").len(), 1);
    assert!(PROGRESS.seen(Step::PlayerReads));
}

#[test]
fn an_empty_locator_bar_passes() {
    static PROGRESS: Progress = Progress::new();
    static READS: PlayerReads = PlayerReads::new(&PROGRESS);
    let session = Session::new(&READS, &BOTH, Vec::new());
    PROGRESS.set(Step::ClientReads);

    session.run(12);

    assert!(PROGRESS.seen(Step::PlayerReads));
}

#[test]
fn a_locator_read_that_never_answers_does_not_pass() {
    let mut run = PlayerReadsRun::new();

    let waived = run.judge(true, Some(ActorUniqueId(77)), &Err(ApiError::NotReady));

    assert!(!waived);
    assert!(!run.passed);
    run.judge(true, Some(ActorUniqueId(77)), &Ok(()));
    assert!(run.passed);
}

#[test]
fn a_unique_id_read_that_fails_does_not_pass() {
    static PROGRESS: Progress = Progress::new();
    static READS: PlayerReads = PlayerReads::new(&PROGRESS);
    let session = Session::with_id(&READS, &BOTH, Vec::new(), None);
    PROGRESS.set(Step::ClientReads);

    session.run(30);

    assert!(!PROGRESS.seen(Step::PlayerReads));
    assert_eq!(session.lines("warn player reads failed samples=10").len(), 1);
    assert!(session.lines("warn player reads waived").is_empty());
}

#[test]
fn nothing_is_read_before_the_client_reads_and_a_reset_starts_again() {
    static PROGRESS: Progress = Progress::new();
    static READS: PlayerReads = PlayerReads::new(&PROGRESS);
    let session = Session::new(&READS, &BOTH, Vec::new());

    session.run(3);
    assert!(session.lines("info player reads").is_empty());

    PROGRESS.set(Step::ClientReads);
    session.run(12);
    READS.reset();
    session.run(2);

    assert_eq!(session.lines("info player reads own=").len(), 12);
}

#[test]
fn a_missing_area_waives_the_step() {
    static PROGRESS: Progress = Progress::new();
    static READS: PlayerReads = PlayerReads::new(&PROGRESS);
    let session = Session::new(&READS, &[Area::ACTOR_UNIQUE_ID], Vec::new());
    PROGRESS.set(Step::ClientReads);

    session.run(30);

    assert!(PROGRESS.seen(Step::PlayerReads));
    assert_eq!(session.lines("warn player reads waived"), ["warn player reads waived area=actor.locator_bar"]);
}

#[test]
fn a_missing_unique_id_area_waives_the_step() {
    static PROGRESS: Progress = Progress::new();
    static READS: PlayerReads = PlayerReads::new(&PROGRESS);
    let session = Session::new(&READS, &[Area::ACTOR_LOCATOR_BAR], Vec::new());
    PROGRESS.set(Step::ClientReads);

    session.run(30);

    assert!(PROGRESS.seen(Step::PlayerReads));
    assert_eq!(session.lines("warn player reads waived"), ["warn player reads waived area=actor.unique_id"]);
    assert_eq!(session.lines("info player reads ok own=none samples=10").len(), 1);
}
