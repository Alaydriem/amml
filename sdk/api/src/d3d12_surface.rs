use std::marker::PhantomData;

use amml_abi::{AmmlD3d12Surface, OverlayCopyD3d12Fn};
use windows::Win32::Graphics::Direct3D12::{
    D3D12_CPU_DESCRIPTOR_HANDLE, ID3D12Device, ID3D12GraphicsCommandList, ID3D12Resource,
};

use crate::{ApiError, ComRef, Size};

/// What a `FramePresent` listener records on in a D3D12 game, from `DrawSurface::d3d12`. It lives no longer than the
/// listener call (`'f`), on the render thread.
///
/// Rules for a listener:
///
/// - The list is for this listener call only. It is open for recording; the mod never closes, resets or executes it,
///   and does not use the queue.
/// - The back buffer is in the `RENDER_TARGET` state when the listener gets the list, and must be in it when the
///   listener returns. The mod gets no pointer to the back buffer.
/// - The list keeps no state between listeners. Each listener sets every state it uses, also the descriptor heaps.
/// - `DrawSurface::d3d12` gives `None` when the first ask of a listener call comes after a listener panicked in the
///   same frame, or after a mod was disabled on the render thread while the frame's list was open. A call that has
///   the surface keeps getting it, also after such a disable inside the call: that list never reaches the GPU, and
///   `copy_back_buffer` gives `NotReady`.
/// - An object used in the list of a frame lives until `SurfaceLost`, or until the `completed` of a later frame is at
///   least that `frame`. Only then is it released, or written again by the CPU.
/// - A mod releases its GPU objects at `SurfaceLost` or in `disable`: the GPU has then finished with everything the
///   mod recorded. It never releases them at `Shutdown`, which comes before the loader waits for the GPU.
pub struct D3d12Surface<'f> {
    surface: AmmlD3d12Surface,
    copy_back_buffer: Option<OverlayCopyD3d12Fn>,
    _frame: PhantomData<&'f ()>,
}

impl<'f> D3d12Surface<'f> {
    /// The surface of `surface`, with the loader's D3D12 copy function.
    ///
    /// # Safety
    /// `surface.device` and `surface.list` are null or live objects of the documented types for `'f`, on this
    /// thread; `copy_back_buffer`, when given, is the loader's function for the running `FramePresent` call.
    #[allow(unsafe_code)]
    pub(crate) unsafe fn new(surface: AmmlD3d12Surface, copy_back_buffer: Option<OverlayCopyD3d12Fn>) -> Option<Self> {
        if surface.device.is_null() || surface.list.is_null() {
            return None;
        }
        Some(Self { surface, copy_back_buffer, _frame: PhantomData })
    }

    /// The back buffer size.
    pub fn size(&self) -> Size {
        Size { width: self.surface.width, height: self.surface.height }
    }

    /// The `DXGI_FORMAT` of the back buffer.
    pub fn format(&self) -> u32 {
        self.surface.format
    }

    /// The epoch of the surface; it changes with each new surface, after `SurfaceLost`.
    pub fn device_epoch(&self) -> u64 {
        self.surface.device_epoch
    }

    /// The `ID3D12Device`. Objects made on it live until `SurfaceLost`.
    pub fn device(&self) -> ComRef<'f, ID3D12Device> {
        // SAFETY: the device is live for `'f` (the contract of `new`).
        #[allow(unsafe_code)]
        unsafe { ComRef::from_loader(self.surface.device) }.unwrap_or_else(ComRef::absent)
    }

    /// The `ID3D12GraphicsCommandList`, open for recording, for this listener call only.
    pub fn list(&self) -> ComRef<'f, ID3D12GraphicsCommandList> {
        // SAFETY: the list is live for `'f` (the contract of `new`).
        #[allow(unsafe_code)]
        unsafe { ComRef::from_loader(self.surface.list) }.unwrap_or_else(ComRef::absent)
    }

    /// The CPU descriptor handle of a render target view of the back buffer.
    pub fn target(&self) -> D3D12_CPU_DESCRIPTOR_HANDLE {
        D3D12_CPU_DESCRIPTOR_HANDLE { ptr: self.surface.target }
    }

    /// The number of this frame.
    pub fn frame(&self) -> u64 {
        self.surface.frame
    }

    /// The last frame number the GPU has finished.
    pub fn completed(&self) -> u64 {
        self.surface.completed
    }

    /// Records a copy of the back buffer, as drawn so far, into `dest`: a resource of `device`, in the `COPY_DEST`
    /// state, with the back buffer's size, the same format (or its sRGB / UNORM twin), one mip and one slice.
    /// `Refused` for a resource of another device, size or format, or outside the `FramePresent` call; `NotReady`
    /// after a listener panicked, or a mod was disabled, earlier in the frame; `NotAvailable` without the overlay.
    pub fn copy_back_buffer(&self, dest: ComRef<'_, ID3D12Resource>) -> Result<(), ApiError> {
        let copy = self.copy_back_buffer.ok_or(ApiError::NotAvailable)?;
        // SAFETY: `dest` borrows a live resource (or is null) for the call; the loader checks it before it records.
        #[allow(unsafe_code)]
        let status = unsafe { copy(dest.as_raw()) };
        ApiError::check(status)
    }
}
