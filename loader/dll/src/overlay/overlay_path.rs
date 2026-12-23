/// How the overlay draws on the bound swap chain, from the kind of its device.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OverlayPath {
    #[default]
    D3d11,
    D3d12,
}

impl OverlayPath {
    /// The path name for the log.
    pub const fn name(self) -> &'static str {
        match self {
            Self::D3d11 => "d3d11",
            Self::D3d12 => "d3d12",
        }
    }
}
