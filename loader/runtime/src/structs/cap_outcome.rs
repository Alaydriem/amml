/// What `RefreshCap::apply` did to an answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CapOutcome {
    /// The answer with every capped time to live; the caller gives these bytes to the game.
    Capped(Vec<u8>),
    /// Nothing to cap; the caller gives the original bytes to the game.
    Unchanged,
    /// The answer is not JSON; the caller gives the original bytes to the game.
    NotJson,
}
