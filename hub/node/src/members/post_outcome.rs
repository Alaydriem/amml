// What became of a post of control states.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PostOutcome {
    Sent,
    // no answer, or the hub could not take it now: tried again at the next look
    Failed,
    // the hub refused the list with this status: tried again after a longer wait
    Refused(u16),
    // the hub takes no states: nothing more is sent until the next registration
    NoRoute,
}
