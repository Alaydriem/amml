use amml_abi::{
    AmmlCameraTable, AmmlInventoryTable, AmmlNetworkTable, AmmlRenderTable, AmmlUiTable, OverlayCopyBackBufferFn,
    OverlayCopyD3d12Fn, OverlayPrepareD3d12Fn, OverlayPrepareSurfaceFn,
};

/// The loader functions a listener trampoline lends to the event of a running call: the copy and prepare functions of
/// a `FramePresent` surface (prepare only when the loader serves `FramePresent::ON_DEMAND_VERSION`, the D3D12 ones
/// only when it serves `FramePresent::D3D12_VERSION`), the ui and
/// inventory tables of a `ScreenRender` view, and the network table of a
/// `PlayerListUpdate` or `PlayerSkinChanged`, the render table of a `WorldRendered` canvas and the camera table of a `CameraSetup` camera.
#[derive(Clone, Copy)]
pub(crate) struct LentTables {
    pub(crate) copy_back_buffer: Option<OverlayCopyBackBufferFn>,
    pub(crate) prepare_surface: Option<OverlayPrepareSurfaceFn>,
    pub(crate) prepare_d3d12: Option<OverlayPrepareD3d12Fn>,
    #[cfg_attr(not(feature = "d3d12"), allow(dead_code))]
    pub(crate) copy_back_buffer_d3d12: Option<OverlayCopyD3d12Fn>,
    pub(crate) ui: Option<AmmlUiTable>,
    pub(crate) inventory: Option<AmmlInventoryTable>,
    pub(crate) network: Option<AmmlNetworkTable>,
    pub(crate) render: Option<AmmlRenderTable>,
    pub(crate) camera: Option<AmmlCameraTable>,
}
