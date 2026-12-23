use super::{CaptureImage, CaptureJob};

/// One copy handed out by `FrameCapture::poll` or `D3d12Capture::poll`: the jobs of the copy, and the image, or `None`
/// when the copy could not be read (not ready within 30 presents, a failed map or a removed device).
#[derive(Debug)]
pub struct CaptureRead {
    pub jobs: Vec<CaptureJob>,
    pub image: Option<CaptureImage>,
}
