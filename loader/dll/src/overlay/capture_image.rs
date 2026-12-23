use std::sync::Arc;

use super::{CapturedImage, PixelRows, ReadbackImage};

/// The picture of one read copy: rows the render thread copied out of a staging texture, or a mapped read-back
/// buffer whose rows the worker reads.
#[derive(Clone, Debug)]
pub enum CaptureImage {
    Owned(Arc<CapturedImage>),
    Mapped(Arc<ReadbackImage>),
}

impl CaptureImage {
    fn rows(&self) -> &dyn PixelRows {
        match self {
            Self::Owned(image) => image.as_ref(),
            Self::Mapped(image) => image.as_ref(),
        }
    }
}

impl PixelRows for CaptureImage {
    fn width(&self) -> u32 {
        self.rows().width()
    }

    fn height(&self) -> u32 {
        self.rows().height()
    }

    fn format(&self) -> u32 {
        self.rows().format()
    }

    fn pitch(&self) -> usize {
        self.rows().pitch()
    }

    fn bytes(&self) -> &[u8] {
        self.rows().bytes()
    }
}
