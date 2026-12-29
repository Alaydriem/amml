// What the start of a flight answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaunchStart {
    // the ticket that ends this flight
    Started(u64),
    // the instance has a flight already
    InFlight,
    // there is no room for one more
    Full,
}
