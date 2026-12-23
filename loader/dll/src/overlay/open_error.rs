use thiserror::Error;

/// Why `FrameRing::open` gave no frame.
#[derive(Debug, Error)]
pub enum OpenError {
    #[error("every frame slot is busy")]
    Full,
    #[error("the frame could not be opened: {0}")]
    Failed(#[from] windows::core::Error),
}
