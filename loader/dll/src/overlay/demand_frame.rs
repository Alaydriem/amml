use amml_abi::AmmlDrawSurface;
use windows::Win32::Graphics::Dxgi::IDXGISwapChain;

use super::{D3d12Frame, DrawSurface, MadeSurface};

/// The frame of a `FramePresent` raise as `prepare_surface` sees it. On demand: the chain presenting, the surface the
/// listeners get before one asks (no context, target or back buffer), and the surface once one asked; a frame whose
/// surface could not be made is not tried again. Settled (no chain): the frame's surface, or none, was decided before
/// the listeners, and `prepare_surface` gives that surface or `NOT_READY`. A frame of the D3D12 path keeps the open
/// list once something asked for it; its `prepare_surface` gives `NOT_READY`. Once it is bound to be dropped (a
/// listener panicked, or a mod was disabled on the drawing thread), its list is not lent again.
pub struct DemandFrame {
    pub chain: Option<IDXGISwapChain>,
    pub waiting: AmmlDrawSurface,
    pub made: Option<MadeSurface>,
    pub refused: bool,
    pub d3d12: bool,
    /// This D3D12 frame will not reach the queue, so its list is lent to nobody and none is opened.
    pub dropped: bool,
    pub open: Option<D3d12Frame>,
}

impl DemandFrame {
    /// An on-demand frame of `chain`, whose listeners get `waiting` until one asks.
    pub fn new(chain: IDXGISwapChain, waiting: AmmlDrawSurface) -> Self {
        Self { chain: Some(chain), waiting, made: None, refused: false, d3d12: false, dropped: false, open: None }
    }

    /// A frame whose surface was made before the listeners (`lent`), or that has none.
    pub fn settled(lent: Option<AmmlDrawSurface>) -> Self {
        let waiting = lent.unwrap_or_else(DrawSurface::empty);
        Self { chain: None, waiting, made: None, refused: lent.is_none(), d3d12: false, dropped: false, open: None }
    }

    /// A frame of the D3D12 path. With no `chain` it can have no list.
    pub fn d3d12(chain: Option<IDXGISwapChain>, waiting: AmmlDrawSurface) -> Self {
        let refused = chain.is_none();
        Self { chain, waiting, made: None, refused, d3d12: true, dropped: false, open: None }
    }

    /// The surface the next listener gets: the made one once a listener asked, else the waiting (or lent) one.
    pub fn current(&self) -> AmmlDrawSurface {
        self.made.as_ref().map_or(self.waiting, MadeSurface::abi)
    }
}
