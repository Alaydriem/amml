use core::ffi::c_void;

/// What a `FramePresent` listener records on in a D3D12 game, from `AmmlOverlayTable::prepare_d3d12`.
///
/// `device` is an `ID3D12Device`, `list` an `ID3D12GraphicsCommandList` open for recording, and `target` the CPU
/// descriptor handle of a render target view of the back buffer. `format` is the `DXGI_FORMAT` of the back buffer.
/// `frame` is the number of this frame and `completed` the last frame number the GPU has finished.
///
/// The struct never grows: `prepare_d3d12` takes no size from the caller, so a new field needs a new function.
///
/// Rules for a listener:
///
/// - `list` is for this listener call only. The back buffer is in the `RENDER_TARGET` state when the listener gets the
///   list, and must be in it when the listener returns. The mod gets no pointer to the back buffer.
/// - The list keeps no state between listeners. Each listener sets every state it uses, also the descriptor heaps.
/// - A listener does not close, reset or submit the list, and does not use the queue.
/// - A resource used in frame `frame` may be released, or written again by the CPU, when a later `completed` is at
///   least that number.
/// - Objects made on `device` live until `SurfaceLost`, and `device_epoch` changes with each new surface. When
///   `SurfaceLost` comes, and when the mod's `disable` runs, the GPU has finished with everything the mod recorded.
///   The mod may release its objects in both.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct AmmlD3d12Surface {
    pub size: u32,
    pub version: u32,
    pub width: u32,
    pub height: u32,
    pub format: u32,
    pub _reserved: u32,
    pub device_epoch: u64,
    pub device: *mut c_void,
    pub list: *mut c_void,
    pub target: usize,
    pub frame: u64,
    pub completed: u64,
}

impl AmmlD3d12Surface {
    /// `size` of a D3D12 surface.
    pub const SIZE_V1: u32 = 72;
}

const _: () = assert!(core::mem::size_of::<AmmlD3d12Surface>() == AmmlD3d12Surface::SIZE_V1 as usize);
