/// Why the server list source refuses a call.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum SourceRefusal {
    #[error("another mod holds the server list source")]
    HeldByOther,
    #[error("the base URL is not an accepted base")]
    BadBase,
    #[error("the calling mod holds no server list source")]
    NotHeld,
}
