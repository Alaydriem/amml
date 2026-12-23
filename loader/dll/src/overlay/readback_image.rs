use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread::{self, ThreadId};

use super::{PixelRows, ReadbackBuffer};

/// A finished copy in a mapped read-back buffer. The buffer is not written again while this value lives. It counts the
/// reads of its rows: those on the thread that made the value (the render thread) and those on any other thread.
pub struct ReadbackImage {
    buffer: Arc<ReadbackBuffer>,
    made_on: ThreadId,
    reads_on_render_thread: AtomicUsize,
    reads_elsewhere: AtomicUsize,
}

impl ReadbackImage {
    /// The image in `buffer`, whose copy the GPU has finished.
    pub(crate) fn new(buffer: Arc<ReadbackBuffer>) -> Self {
        Self {
            buffer,
            made_on: thread::current().id(),
            reads_on_render_thread: AtomicUsize::new(0),
            reads_elsewhere: AtomicUsize::new(0),
        }
    }

    pub fn reads_on_render_thread(&self) -> usize {
        self.reads_on_render_thread.load(Ordering::Relaxed)
    }

    pub fn reads_elsewhere(&self) -> usize {
        self.reads_elsewhere.load(Ordering::Relaxed)
    }
}

impl PixelRows for ReadbackImage {
    fn width(&self) -> u32 {
        self.buffer.footprint().Footprint.Width
    }

    fn height(&self) -> u32 {
        self.buffer.footprint().Footprint.Height
    }

    fn format(&self) -> u32 {
        self.buffer.footprint().Footprint.Format.0 as u32
    }

    fn pitch(&self) -> usize {
        self.buffer.footprint().Footprint.RowPitch as usize
    }

    fn bytes(&self) -> &[u8] {
        let reads =
            if thread::current().id() == self.made_on { &self.reads_on_render_thread } else { &self.reads_elsewhere };
        reads.fetch_add(1, Ordering::Relaxed);
        // SAFETY: the copy is finished, and the pool records no other one into a buffer that an image holds.
        unsafe { self.buffer.rows() }
    }
}

impl fmt::Debug for ReadbackImage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ReadbackImage")
            .field("width", &self.width())
            .field("height", &self.height())
            .field("format", &self.format())
            .finish_non_exhaustive()
    }
}
