use amml_api::DrawSurface;
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct3D11::ID3D11DeviceContext1;
use windows::core::Interface;

use crate::OverlayChecks;

/// Draws the magenta square of the overlay checks on a D3D11 or a D3D12 surface. It clears one rectangle of the back
/// buffer, so it sets no pipeline state.
pub struct SquarePainter;

impl Default for SquarePainter {
    fn default() -> Self {
        Self::new()
    }
}

impl SquarePainter {
    pub const fn new() -> Self {
        Self
    }

    /// Draws the square; false when the surface gives no object to draw with.
    pub fn draw(&self, surface: &DrawSurface<'_>) -> bool {
        if surface.is_d3d12() { Self::draw_d3d12(surface) } else { Self::draw_d3d11(surface) }
    }

    fn draw_d3d11(surface: &DrawSurface<'_>) -> bool {
        let rect = Self::rect();
        surface
            .context()
            .with(|context| {
                let context = context.cast::<ID3D11DeviceContext1>().ok()?;
                surface.target().with(|target| {
                    // SAFETY: the view and the context belong to the surface's device and are live for this
                    // `FramePresent` call, on its thread.
                    #[allow(unsafe_code)]
                    unsafe {
                        context.ClearView(target, &OverlayChecks::MAGENTA, Some(&[rect]));
                    }
                })
            })
            .flatten()
            .is_some()
    }

    fn draw_d3d12(surface: &DrawSurface<'_>) -> bool {
        let Some(surface) = surface.d3d12() else {
            return false;
        };
        let target = surface.target();
        surface
            .list()
            .with(|list| {
                // SAFETY: the list is open and the view is of the back buffer, which is a render target, both for
                // this `FramePresent` call, on its thread.
                #[allow(unsafe_code)]
                unsafe {
                    list.ClearRenderTargetView(target, &OverlayChecks::MAGENTA, Some(&[Self::rect()]));
                }
            })
            .is_some()
    }

    fn rect() -> RECT {
        let pixel = |value: u32| i32::try_from(value).unwrap_or(i32::MAX);
        RECT {
            left: pixel(OverlayChecks::SQUARE_X),
            top: pixel(OverlayChecks::SQUARE_Y),
            right: pixel(OverlayChecks::SQUARE_X + OverlayChecks::SQUARE),
            bottom: pixel(OverlayChecks::SQUARE_Y + OverlayChecks::SQUARE),
        }
    }
}
