use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use amml_api::{Area, Client, LocalPlayer, LocatorEntry, Logger};

use crate::{PlayerReadsRun, Progress, Step};

/// The reads of the local player: once the client reads passed, it logs the own actor id and each
/// locator bar entry once a `PERIOD`, `SAMPLES` times. The step passes when one sample had an id and
/// an answer of the locator bar, with or without entries. A read whose area is not available is
/// waived, with one warning that names the area.
pub struct PlayerReads {
    progress: &'static Progress,
    run: Mutex<PlayerReadsRun>,
}

impl PlayerReads {
    pub const SAMPLES: u32 = 10;
    pub const PERIOD: Duration = Duration::from_secs(1);

    pub const fn new(progress: &'static Progress) -> Self {
        Self { progress, run: Mutex::new(PlayerReadsRun::new()) }
    }

    /// Forgets every sample.
    pub fn reset(&self) {
        *self.run.lock().unwrap_or_else(PoisonError::into_inner) = PlayerReadsRun::new();
    }

    /// One client tick of the primary client at `now`. `unique_id_offered` says whether the loader
    /// serves `Area::ACTOR_UNIQUE_ID`: `unique_id` cannot tell that from a failed read.
    pub fn client_tick(&self, log: Logger, client: Option<Client<'_>>, unique_id_offered: bool, now: Instant) {
        if !self.progress.seen(Step::ClientReads) {
            return;
        }
        let mut run = self.run.lock().unwrap_or_else(PoisonError::into_inner);
        let early = run.last.is_some_and(|last| now.saturating_duration_since(last) < Self::PERIOD);
        if run.samples >= Self::SAMPLES || early {
            return;
        }
        let Some(player) = client.and_then(|client| client.local_player()) else {
            return;
        };
        run.samples += 1;
        run.last = Some(now);
        if run.samples == 1 && !unique_id_offered {
            Self::waived(log, Area::ACTOR_UNIQUE_ID);
        }
        Self::sample(&mut run, log, &player, unique_id_offered);
        if run.samples == Self::SAMPLES {
            self.finish(&run, log);
        }
    }

    fn sample(run: &mut PlayerReadsRun, log: Logger, player: &LocalPlayer<'_>, unique_id_offered: bool) {
        run.reserve();
        let own = player.unique_id();
        let read = player.locator_bar(&mut run.entries);
        let own_text = own.map_or_else(|| "none".to_string(), |own| own.0.to_string());
        let read_text = match &read {
            Ok(()) => "ok".to_string(),
            Err(error) => error.to_string(),
        };
        let entries = run.entries.len().to_string();
        log.info("player reads", &[("own", &own_text), ("read", &read_text), ("entries", &entries)]);
        for entry in &run.entries {
            Self::log_entry(log, entry);
        }
        if run.judge(unique_id_offered, own, &read) {
            Self::waived(log, Area::ACTOR_LOCATOR_BAR);
        }
    }

    fn waived(log: Logger, area: Area) {
        log.warn("player reads waived", &[("area", area.id)]);
    }

    fn log_entry(log: Logger, entry: &LocatorEntry) {
        let LocatorEntry { actor, position, dimension, color, live } = entry;
        let color = format!("#{:02x}{:02x}{:02x}{:02x}", color.r, color.g, color.b, color.a);
        log.info(
            "locator entry",
            &[
                ("actor", &actor.0.to_string()),
                ("x", &position.x.to_string()),
                ("y", &position.y.to_string()),
                ("z", &position.z.to_string()),
                ("dimension", &dimension.to_string()),
                ("color", &color),
                ("live", if *live { "true" } else { "false" }),
            ],
        );
    }

    fn finish(&self, run: &PlayerReadsRun, log: Logger) {
        let samples = run.samples.to_string();
        if run.passed {
            self.progress.set(Step::PlayerReads);
            let own = run.own.map_or_else(|| "none".to_string(), |own| own.0.to_string());
            log.info("player reads ok", &[("own", &own), ("samples", &samples)]);
        } else {
            log.warn("player reads failed", &[("samples", &samples)]);
        }
    }
}
