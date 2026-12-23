use amml_abi::AmmlSurfaceLoss;

/// Why a draw surface was lost (`SurfaceLost`). A value this crate does not know is `Other`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SurfaceLoss {
    /// The render device was removed, reset or replaced.
    DeviceChanged,
    /// The swap chain of the bound window was replaced.
    ChainReplaced,
    /// The drawing of a frame was not submitted, so the uploads recorded in it are lost; the device and the chain stay.
    FrameDropped,
    Other,
}

impl From<AmmlSurfaceLoss> for SurfaceLoss {
    fn from(loss: AmmlSurfaceLoss) -> Self {
        match loss {
            AmmlSurfaceLoss::DEVICE_CHANGED => Self::DeviceChanged,
            AmmlSurfaceLoss::CHAIN_REPLACED => Self::ChainReplaced,
            AmmlSurfaceLoss::FRAME_DROPPED => Self::FrameDropped,
            _ => Self::Other,
        }
    }
}
