use std::time::Duration;

// How long a `/controls` socket waits: how often it pings, and how long one send may take.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ControlsTiming {
    ping_every: Duration,
    send_wait: Duration,
}

impl ControlsTiming {
    pub const PING_EVERY: Duration = Duration::from_secs(10);
    pub const SEND_WAIT: Duration = Duration::from_secs(10);
    // a client that answers none of this many pings is gone
    pub const MISSED_PINGS: u32 = 3;

    pub fn new(ping_every: Duration, send_wait: Duration) -> Self {
        Self { ping_every, send_wait }
    }

    pub fn ping_every(&self) -> Duration {
        self.ping_every
    }

    pub fn send_wait(&self) -> Duration {
        self.send_wait
    }

    pub fn silence_limit(&self) -> Duration {
        self.ping_every * Self::MISSED_PINGS
    }
}

impl Default for ControlsTiming {
    fn default() -> Self {
        Self::new(Self::PING_EVERY, Self::SEND_WAIT)
    }
}
