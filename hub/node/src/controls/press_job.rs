use tokio::time::Instant;

// A press that waits its turn, with the time its answer is due.
pub(crate) struct PressJob {
    pub press: u64,
    // None is any running instance
    pub instance: Option<String>,
    pub mod_id: String,
    pub control: String,
    pub step: i8,
    pub deadline: Instant,
}
