use super::LaunchStart;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

// The launches a control started and that did not end yet, one per instance. At most `CAPACITY` at once: a further
// one is refused. One that does not end within the limit is dropped by `expire`.
pub struct LaunchFlight {
    limit: Duration,
    // by instance name: the ticket of the launch and when it began
    flights: Mutex<HashMap<String, (u64, Instant)>>,
    tickets: AtomicU64,
}

impl LaunchFlight {
    pub const CAPACITY: usize = 16;

    pub fn new(limit: Duration) -> LaunchFlight {
        LaunchFlight { limit, flights: Mutex::new(HashMap::new()), tickets: AtomicU64::new(0) }
    }

    // one look under the lock, so of two presses at once one starts and the other sees it
    pub fn start(&self, name: &str) -> LaunchStart {
        let mut flights = self.lock();
        if flights.contains_key(name) {
            return LaunchStart::InFlight;
        }
        if flights.len() >= Self::CAPACITY {
            return LaunchStart::Full;
        }
        let ticket = self.tickets.fetch_add(1, Ordering::Relaxed);
        flights.insert(name.to_owned(), (ticket, Instant::now()));
        LaunchStart::Started(ticket)
    }

    // a ticket whose flight expired does not end a later flight of the same instance
    pub fn finish(&self, name: &str, ticket: u64) {
        let mut flights = self.lock();
        if flights.get(name).is_some_and(|(held, _)| *held == ticket) {
            flights.remove(name);
        }
    }

    // drops the flights past the limit; true when one was dropped
    pub fn expire(&self) -> bool {
        let mut flights = self.lock();
        let before = flights.len();
        flights.retain(|_, (_, since)| since.elapsed() < self.limit);
        flights.len() != before
    }

    pub fn contains(&self, name: &str) -> bool {
        self.lock().contains_key(name)
    }

    pub fn is_empty(&self) -> bool {
        self.lock().is_empty()
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<String, (u64, Instant)>> {
        self.flights.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}
