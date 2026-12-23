use std::cell::RefCell;

use amml_abi::{AmmlDrawSurface, AmmlStatus};
use windows::Win32::Graphics::Dxgi::IDXGISwapChain;

use super::{D3d12Frame, DemandFrame, MadeSurface};

thread_local! {
    // The on-demand frame of the `FramePresent` this thread is raising now; none outside one.
    static FRAME: RefCell<Option<DemandFrame>> = const { RefCell::new(None) };
}

/// The window of a `FramePresent` raise for `AmmlOverlayTable::prepare_surface`. The value `open` gives marks that
/// window on this thread; when it drops, also when a panic unwinds through the listeners, the frame goes, and with it
/// any surface made on demand: the state is put back before the original Present. A settled frame
/// (`DemandFrame::settled`) lends the surface made before the listeners. A D3D12 frame (`DemandFrame::d3d12`) holds the
/// open list here, so a panic that unwinds closes it.
pub struct SurfaceDemand {
    open: bool,
}

impl SurfaceDemand {
    /// Opens the window for `frame` on this thread until the value drops.
    pub fn open(frame: DemandFrame) -> Self {
        let open = FRAME.try_with(|slot| *slot.borrow_mut() = Some(frame)).is_ok();
        Self { open }
    }

    /// The surface the next listener gets, inside the window on this thread.
    pub fn current() -> Option<AmmlDrawSurface> {
        FRAME.try_with(|slot| slot.borrow().as_ref().map(DemandFrame::current)).ok().flatten()
    }

    /// The frame's surface: the one made already (on demand or before the listeners), or the one `make` makes for
    /// the chain now. `REFUSED` outside the window on this thread; `NOT_READY` for a settled frame with no surface,
    /// and when `make` made none, then and for the rest of the frame.
    pub fn prepare(make: impl FnOnce(&IDXGISwapChain) -> Option<MadeSurface>) -> Result<AmmlDrawSurface, AmmlStatus> {
        let step = FRAME
            .try_with(|slot| match slot.borrow().as_ref() {
                None => Err(AmmlStatus::REFUSED),
                Some(frame) if frame.d3d12 => Err(AmmlStatus::NOT_READY),
                Some(frame) if frame.refused => Err(AmmlStatus::NOT_READY),
                Some(frame) => match (&frame.made, &frame.chain) {
                    (Some(made), _) => Ok(Ok(made.abi())),
                    (None, None) => Ok(Ok(frame.waiting)),
                    (None, Some(chain)) => Ok(Err(chain.clone())),
                },
            })
            .unwrap_or(Err(AmmlStatus::REFUSED))?;
        let chain = match step {
            Ok(made) => return Ok(made),
            Err(chain) => chain,
        };
        // No borrow of the slot is held while the surface is made.
        let made = make(&chain);
        FRAME
            .try_with(|slot| {
                let mut slot = slot.borrow_mut();
                let Some(frame) = slot.as_mut() else {
                    return Err(AmmlStatus::REFUSED);
                };
                match made {
                    Some(made) => {
                        let surface = made.abi();
                        frame.made = Some(made);
                        Ok(surface)
                    }
                    None => {
                        frame.refused = true;
                        Err(AmmlStatus::NOT_READY)
                    }
                }
            })
            .unwrap_or(Err(AmmlStatus::REFUSED))
    }

    /// Runs `then` with the open list of this thread's D3D12 frame and its device epoch; `make` opens the list on the
    /// first call of the frame. `then` must not call into this window again. `REFUSED` outside the window;
    /// `NOT_READY` for a frame of the D3D11 path, after `note_drop` or `drop_d3d12`, and when no list can be opened,
    /// then and for the rest of the frame.
    pub fn with_d3d12<R>(
        make: impl FnOnce(&IDXGISwapChain) -> Option<D3d12Frame>,
        then: impl FnOnce(&D3d12Frame, u64) -> R,
    ) -> Result<R, AmmlStatus> {
        let chain = FRAME
            .try_with(|slot| match slot.borrow().as_ref() {
                None => Err(AmmlStatus::REFUSED),
                Some(frame) if !frame.d3d12 || frame.refused || frame.dropped => Err(AmmlStatus::NOT_READY),
                Some(frame) if frame.open.is_some() => Ok(None),
                Some(frame) => frame.chain.clone().map(Some).ok_or(AmmlStatus::NOT_READY),
            })
            .unwrap_or(Err(AmmlStatus::REFUSED))?;
        // No borrow of the slot is held while the list is opened.
        let made = chain.map(|chain| make(&chain));
        FRAME
            .try_with(|slot| {
                let mut slot = slot.borrow_mut();
                let Some(frame) = slot.as_mut() else {
                    return Err(AmmlStatus::REFUSED);
                };
                if let Some(made) = made {
                    frame.refused = made.is_none();
                    frame.open = made;
                }
                let epoch = frame.waiting.device_epoch;
                frame.open.as_ref().map(|open| then(open, epoch)).ok_or(AmmlStatus::NOT_READY)
            })
            .unwrap_or(Err(AmmlStatus::REFUSED))
    }

    /// This thread's frame will not reach the queue: its list is not lent again.
    pub fn note_drop() {
        let _ = FRAME.try_with(|slot| {
            if let Some(frame) = slot.borrow_mut().as_mut() {
                frame.dropped = true;
            }
        });
    }

    /// True after `note_drop` in this thread's frame.
    pub fn is_dropped() -> bool {
        FRAME.try_with(|slot| slot.borrow().as_ref().is_some_and(|frame| frame.dropped)).unwrap_or(false)
    }

    /// Takes the open D3D12 list of this thread's frame out to be dropped, and lends no other in this frame.
    pub fn drop_d3d12() -> Option<D3d12Frame> {
        let open = Self::take_d3d12();
        if open.is_some() {
            Self::note_drop();
        }
        open
    }

    /// The open D3D12 list of this thread's frame, taken out to be submitted or dropped.
    pub fn take_d3d12() -> Option<D3d12Frame> {
        FRAME.try_with(|slot| slot.borrow_mut().as_mut().and_then(|frame| frame.open.take())).ok().flatten()
    }

    /// True inside the window of a D3D12 frame on this thread.
    pub fn is_d3d12() -> bool {
        FRAME.try_with(|slot| slot.borrow().as_ref().is_some_and(|frame| frame.d3d12)).unwrap_or(false)
    }

    /// True while an open D3D12 list of this thread's frame holds the back buffer.
    pub fn holds_back_buffer() -> bool {
        FRAME.try_with(|slot| slot.borrow().as_ref().is_some_and(|frame| frame.open.is_some())).unwrap_or(false)
    }
}

impl Drop for SurfaceDemand {
    fn drop(&mut self) {
        if self.open {
            // The frame drops after the slot's borrow ends, so its guards run with the slot free.
            let frame = FRAME.try_with(|slot| slot.borrow_mut().take()).ok().flatten();
            drop(frame);
        }
    }
}
