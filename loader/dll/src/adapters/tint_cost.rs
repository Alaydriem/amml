use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

/// What the biome tint costs on the chunk build threads: the blocks it looked at and painted, the block edges
/// with a line and the quads it added for them, and the times of 1 block in `SAMPLE`: the game's own call, and what the loader adds to the block after it, apart for
/// a painted block (with the extra game calls for its lines) and one it does not paint. Counted only when on
/// (`AMML_PERF=1` at install); a window closes, and gives its `perf` line, at the first section that closes at least
/// `MIN_SPAN` after it started.
pub struct TintCost {
    on: bool,
    calls: AtomicU64,
    hits: AtomicU64,
    timed: AtomicU64,
    game_ns: AtomicU64,
    misses: AtomicU64,
    miss_ns: AtomicU64,
    timed_hits: AtomicU64,
    hit_ns: AtomicU64,
    lines: AtomicU64,
    quads: AtomicU64,
    started: Mutex<Option<Instant>>,
}

impl TintCost {
    /// The variable that turns the counts on, with the value `1`.
    pub const ENV: &'static str = "AMML_PERF";
    pub const MIN_SPAN: Duration = Duration::from_secs(10);
    /// One block in this many is timed.
    pub const SAMPLE: u64 = 64;

    pub fn new(on: bool) -> Self {
        Self {
            on,
            calls: AtomicU64::new(0),
            hits: AtomicU64::new(0),
            timed: AtomicU64::new(0),
            game_ns: AtomicU64::new(0),
            misses: AtomicU64::new(0),
            miss_ns: AtomicU64::new(0),
            timed_hits: AtomicU64::new(0),
            hit_ns: AtomicU64::new(0),
            lines: AtomicU64::new(0),
            quads: AtomicU64::new(0),
            started: Mutex::new(None),
        }
    }

    /// On when `AMML_PERF` is `1` in the environment now.
    pub fn from_env() -> Self {
        Self::new(std::env::var(Self::ENV).is_ok_and(|value| value == "1"))
    }

    /// Counts one block; the start time of a block that is timed.
    pub fn start_block(&self) -> Option<Instant> {
        if !self.on {
            return None;
        }
        self.calls.fetch_add(1, Ordering::Relaxed).is_multiple_of(Self::SAMPLE).then(Instant::now)
    }

    /// The block is of the tinted biome.
    pub fn note_hit(&self) {
        if self.on {
            self.hits.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// The lines of a painted block: for each of its quads, one bit of `edges` for each edge with a line.
    pub fn note_lines(&self, edges: &[u8]) {
        if self.on {
            let lines = edges.iter().map(|edge| u64::from(edge.count_ones())).sum();
            self.lines.fetch_add(lines, Ordering::Relaxed);
        }
    }

    /// The quads added to the mesh for the lines of a block.
    pub fn note_quads(&self, quads: usize) {
        if self.on {
            self.quads.fetch_add(quads as u64, Ordering::Relaxed);
        }
    }

    /// The times of a timed block: the game's call, and the loader's own work after it.
    pub fn note_timed(&self, game: Duration, own: Duration, hit: bool) {
        let nanos = |span: Duration| u64::try_from(span.as_nanos()).unwrap_or(u64::MAX);
        self.timed.fetch_add(1, Ordering::Relaxed);
        self.game_ns.fetch_add(nanos(game), Ordering::Relaxed);
        let (count, sum) = if hit { (&self.timed_hits, &self.hit_ns) } else { (&self.misses, &self.miss_ns) };
        count.fetch_add(1, Ordering::Relaxed);
        sum.fetch_add(nanos(own), Ordering::Relaxed);
    }

    /// At `now`: logs the line of a window that closes and starts the next one there. Whether it logged.
    pub fn log_due(&self, now: Instant) -> bool {
        if !self.on {
            return false;
        }
        {
            let mut started = self.started.lock().unwrap_or_else(PoisonError::into_inner);
            let since = *started.get_or_insert(now);
            if now.saturating_duration_since(since) < Self::MIN_SPAN {
                return false;
            }
            *started = Some(now);
        }
        let take = |count: &AtomicU64| count.swap(0, Ordering::Relaxed);
        let (timed, misses) = (take(&self.timed).max(1), take(&self.misses).max(1));
        let timed_hits = take(&self.timed_hits).max(1);
        curia::info!("perf", {
            area: "biome tint cost",
            calls: take(&self.calls),
            hits: take(&self.hits),
            lines: take(&self.lines),
            quads: take(&self.quads),
            miss_ns: take(&self.miss_ns) / misses,
            hit_ns: take(&self.hit_ns) / timed_hits,
            game_ns: take(&self.game_ns) / timed
        });
        true
    }
}
