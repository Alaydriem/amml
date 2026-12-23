use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use amml_api::{ComRef, DrawSurface, Logger, Size};
use windows::Win32::Graphics::Direct3D11::{D3D11_TEXTURE2D_DESC, D3D11_USAGE_DEFAULT};
use windows::Win32::Graphics::Direct3D12::{
    D3D12_HEAP_FLAG_NONE, D3D12_HEAP_PROPERTIES, D3D12_HEAP_TYPE_DEFAULT, D3D12_RESOURCE_DESC,
    D3D12_RESOURCE_DIMENSION_TEXTURE2D, D3D12_RESOURCE_STATE_COPY_DEST, ID3D12Resource,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT, DXGI_SAMPLE_DESC};

/// The one `copy_back_buffer` check of a run: a texture like the back buffer on the surface's device, and a copy
/// into it. A D3D12 texture is kept until the GPU has finished its frame.
pub struct CopyCheck {
    done: AtomicBool,
    // The D3D12 texture, with the frame whose list writes it.
    held: Mutex<Option<(ID3D12Resource, u64)>>,
}

impl Default for CopyCheck {
    fn default() -> Self {
        Self::new()
    }
}

impl CopyCheck {
    pub const fn new() -> Self {
        Self { done: AtomicBool::new(false), held: Mutex::new(None) }
    }

    /// Copies the back buffer of `surface` and logs the result, the first time only.
    pub fn run_once(&self, log: Logger, surface: &DrawSurface<'_>) {
        if self.done.swap(true, Ordering::AcqRel) {
            return;
        }
        if surface.is_d3d12() {
            self.d3d12(log, surface);
        } else {
            Self::d3d11(log, surface);
        }
    }

    /// Releases the kept texture. Only while the GPU has finished with it.
    pub fn release(&self) {
        *self.lock() = None;
    }

    /// As `release`, and the check runs again.
    pub fn reset(&self) {
        self.release();
        self.done.store(false, Ordering::Release);
    }

    // Makes a texture like the back buffer on the surface's device and copies the back buffer into it.
    fn d3d11(log: Logger, surface: &DrawSurface<'_>) {
        let size = surface.size();
        let desc = D3D11_TEXTURE2D_DESC {
            Width: size.width,
            Height: size.height,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT(i32::try_from(surface.format()).unwrap_or(0)),
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: 0,
            CPUAccessFlags: 0,
            MiscFlags: 0,
        };
        let texture = surface
            .device()
            .with(|device| {
                let mut texture = None;
                // SAFETY: `desc` and the out pointer are live locals; the device is live for this call.
                #[allow(unsafe_code)]
                let made = unsafe { device.CreateTexture2D(&desc, None, Some(&mut texture)) };
                made.ok().and(texture)
            })
            .flatten();
        let Some(texture) = texture else {
            log.info("copy back buffer", &[("ok", "false"), ("error", "no texture")]);
            return;
        };
        match surface.copy_back_buffer(ComRef::from_interface(&texture)) {
            Ok(()) => log.info("copy back buffer", &[("ok", "true"), ("size", &Self::size_text(size))]),
            Err(error) => log.info("copy back buffer", &[("ok", "false"), ("error", &error.to_string())]),
        }
    }

    // The same check on the D3D12 path: the copy is recorded on the list, so the texture stays until the GPU has
    // finished the frame.
    fn d3d12(&self, log: Logger, surface: &DrawSurface<'_>) {
        let size = surface.size();
        let Some(d3d12) = surface.d3d12() else {
            log.info("copy back buffer", &[("ok", "false"), ("error", "no d3d12 surface")]);
            return;
        };
        let desc = D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
            Width: u64::from(size.width),
            Height: size.height,
            DepthOrArraySize: 1,
            MipLevels: 1,
            Format: DXGI_FORMAT(i32::try_from(surface.format()).unwrap_or(0)),
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            ..Default::default()
        };
        let heap = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() };
        let texture = d3d12
            .device()
            .with(|device| {
                let mut texture: Option<ID3D12Resource> = None;
                // SAFETY: `heap`, `desc` and the out pointer are live locals; the device is live for this call.
                #[allow(unsafe_code)]
                let made = unsafe {
                    device.CreateCommittedResource(
                        &heap,
                        D3D12_HEAP_FLAG_NONE,
                        &desc,
                        D3D12_RESOURCE_STATE_COPY_DEST,
                        None,
                        &mut texture,
                    )
                };
                made.ok().and(texture)
            })
            .flatten();
        let Some(texture) = texture else {
            log.info("copy back buffer", &[("ok", "false"), ("error", "no texture")]);
            return;
        };
        match d3d12.copy_back_buffer(ComRef::from_interface(&texture)) {
            Ok(()) => {
                *self.lock() = Some((texture, d3d12.frame()));
                log.info("copy back buffer", &[("ok", "true"), ("size", &Self::size_text(size))]);
            }
            Err(error) => log.info("copy back buffer", &[("ok", "false"), ("error", &error.to_string())]),
        }
    }

    /// Releases the texture of the D3D12 copy once the GPU has finished its frame.
    pub fn release_finished(&self, surface: &DrawSurface<'_>) {
        let mut held = self.lock();
        if let Some((_, frame)) = held.as_ref()
            && surface.d3d12().is_some_and(|surface| surface.completed() >= *frame)
        {
            *held = None;
        }
    }

    fn lock(&self) -> MutexGuard<'_, Option<(ID3D12Resource, u64)>> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn size_text(size: Size) -> String {
        format!("{}x{}", size.width, size.height)
    }
}
