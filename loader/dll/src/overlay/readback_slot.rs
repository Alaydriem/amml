use std::sync::Arc;

use super::{CaptureJob, ReadbackBuffer};

/// One place of the read-back pool and the copy it holds. The buffer is kept between copies of the same size and
/// format.
#[derive(Default)]
pub struct ReadbackSlot {
    pub buffer: Option<Arc<ReadbackBuffer>>,
    /// The jobs of the copy in the buffer; empty once it was read or failed.
    pub jobs: Vec<CaptureJob>,
    /// The frame that holds the last copy into the buffer; 0 for none.
    pub number: u64,
    /// The presents the copy has waited for the GPU.
    pub waited: u32,
    /// The buffer goes as soon as the GPU is done with it.
    pub retired: bool,
}

impl ReadbackSlot {
    pub const fn new() -> Self {
        Self { buffer: None, jobs: Vec::new(), number: 0, waited: 0, retired: false }
    }

    /// True when a new copy may go into the slot: no job waits, the GPU has finished the last copy and nothing reads
    /// the buffer.
    pub fn is_free(&self, completed: u64) -> bool {
        self.jobs.is_empty()
            && self.number <= completed
            && self.buffer.as_ref().is_none_or(|buffer| Arc::strong_count(buffer) == 1)
    }
}
