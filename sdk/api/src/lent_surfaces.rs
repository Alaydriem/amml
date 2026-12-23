use std::any::TypeId;
use std::cell::RefCell;

#[cfg(feature = "d3d12")]
use amml_abi::{AmmlD3d12Surface, OverlayCopyD3d12Fn};
use amml_abi::{
    AmmlDrawSurface, FramePresent, OverlayCopyBackBufferFn, OverlayPrepareD3d12Fn, OverlayPrepareSurfaceFn,
};

use crate::lent_tables::LentTables;

thread_local! {
    // The surfaces of the `FramePresent` calls running on this thread, innermost last.
    static LENT: RefCell<Vec<LentSurface>> = const { RefCell::new(Vec::new()) };
}

/// One `FramePresent` call in progress: the address of the event the listener got, the surface as
/// the loader wrote it before the call, the loader's copy and prepare functions, and what the loader
/// answered when the call asked for its D3D12 surface.
#[derive(Clone, Copy)]
pub(crate) struct LentSurface {
    pub(crate) event: usize,
    pub(crate) surface: AmmlDrawSurface,
    pub(crate) copy_back_buffer: Option<OverlayCopyBackBufferFn>,
    pub(crate) prepare_surface: Option<OverlayPrepareSurfaceFn>,
    pub(crate) prepare_d3d12: Option<OverlayPrepareD3d12Fn>,
    #[cfg(feature = "d3d12")]
    pub(crate) copy_back_buffer_d3d12: Option<OverlayCopyD3d12Fn>,
    // `None` until the call asks; `Some(None)` when the loader gave no surface.
    #[cfg(feature = "d3d12")]
    d3d12: Option<Option<AmmlD3d12Surface>>,
}

/// The surfaces the listener trampoline lends for one call. `FramePresentExt::surface` builds a
/// `DrawSurface` only for the event of a running call, and from the copy taken before the call, so
/// a listener that writes the event's surface fields, copies the event or keeps it past the call
/// gets no surface from it.
pub(crate) struct LentSurfaces {
    // Whether `lend` pushed an entry that the drop pops.
    pushed: bool,
}

impl LentSurfaces {
    /// For an `E` that is `FramePresent`, records `event` for the call until the returned guard drops;
    /// for any other event it records nothing.
    ///
    /// # Safety
    /// `event` points to a live `E` for the call, of at least `size_of::<E>()` bytes.
    #[allow(unsafe_code)]
    pub(crate) unsafe fn lend<E: 'static>(event: *const E, tables: &LentTables) -> Self {
        if TypeId::of::<E>() != TypeId::of::<FramePresent>() {
            return Self { pushed: false };
        }
        let present = event.cast::<FramePresent>();
        // SAFETY: `E` is `FramePresent` and the caller guarantees the whole struct is readable.
        let surface = unsafe { core::ptr::addr_of!((*present).surface).read() };
        let entry = LentSurface {
            event: present.addr(),
            surface,
            copy_back_buffer: tables.copy_back_buffer,
            prepare_surface: tables.prepare_surface,
            prepare_d3d12: tables.prepare_d3d12,
            #[cfg(feature = "d3d12")]
            copy_back_buffer_d3d12: tables.copy_back_buffer_d3d12,
            #[cfg(feature = "d3d12")]
            d3d12: None,
        };
        let pushed = LENT.try_with(|lent| lent.borrow_mut().push(entry)).is_ok();
        Self { pushed }
    }

    /// The surface lent for the event at `event`, when its call runs on this thread.
    pub(crate) fn find(event: *const FramePresent) -> Option<LentSurface> {
        Self::at(event.addr())
    }

    fn at(address: usize) -> Option<LentSurface> {
        LENT.try_with(|lent| lent.borrow().iter().rev().find(|entry| entry.event == address).copied()).ok().flatten()
    }

    /// The D3D12 surface of the running call of the event at `address`, with the loader's D3D12 copy function. The
    /// first ask of the call takes it from the loader, which opens the frame's list; `None` when the loader gives
    /// none, and the loader is not asked again in this call.
    #[cfg(feature = "d3d12")]
    pub(crate) fn d3d12(address: usize) -> Option<(AmmlD3d12Surface, Option<OverlayCopyD3d12Fn>)> {
        let entry = Self::at(address)?;
        let answer = match entry.d3d12 {
            Some(answer) => answer,
            None => {
                // No borrow of `LENT` is held while the loader runs.
                let answer = Self::ask(entry.prepare_d3d12?);
                let _ = LENT.try_with(|lent| {
                    if let Some(held) = lent.borrow_mut().iter_mut().rev().find(|held| held.event == address) {
                        held.d3d12 = Some(answer);
                    }
                });
                answer
            }
        };
        answer.map(|surface| (surface, entry.copy_back_buffer_d3d12))
    }

    // The surface `prepare` gives now, when it is a whole one.
    #[cfg(feature = "d3d12")]
    fn ask(prepare: OverlayPrepareD3d12Fn) -> Option<AmmlD3d12Surface> {
        let mut out = std::mem::MaybeUninit::<AmmlD3d12Surface>::zeroed();
        // SAFETY: `out` is writable for the call; the loader checks that this runs inside its `FramePresent` raise on
        // this thread.
        #[allow(unsafe_code)]
        let status = unsafe { prepare(out.as_mut_ptr()) };
        // SAFETY: all zero bytes are a valid surface (null pointers), and the loader writes a whole one on `OK`.
        #[allow(unsafe_code)]
        let made = unsafe { out.assume_init() };
        let whole =
            status.is_ok() && made.size >= AmmlD3d12Surface::SIZE_V1 && !made.device.is_null() && !made.list.is_null();
        whole.then_some(made)
    }
}

impl Drop for LentSurfaces {
    fn drop(&mut self) {
        if self.pushed {
            let _ = LENT.try_with(|lent| lent.borrow_mut().pop());
        }
    }
}
