use windows::Win32::Graphics::Direct3D11::{ID3D11Device, ID3D11DeviceContext};
use windows::Win32::Graphics::Dxgi::IDXGISwapChain;

/// The device listeners draw with on a D3D11 chain: the game's own device and immediate context. A D3D12 chain is
/// drawn with `D3d12Device` instead. Render thread only; it lives until the surface of its epoch is lost.
pub struct OverlayDevice {
    pub device: ID3D11Device,
    pub context: ID3D11DeviceContext,
}

impl OverlayDevice {
    /// The D3D11 device of `chain`. `None`, logged, when the chain has none or gives no immediate context.
    pub fn start(chain: &IDXGISwapChain) -> Option<Self> {
        // SAFETY: the chain is live for the Present that called this.
        let Ok(device) = (unsafe { chain.GetDevice::<ID3D11Device>() }) else {
            curia::error!("overlay swap chain has neither a D3D11 nor a D3D12 device");
            return None;
        };
        // SAFETY: the device is live.
        match unsafe { device.GetImmediateContext() } {
            Ok(context) => Some(Self { device, context }),
            Err(_) => {
                curia::error!("overlay could not get the game's D3D11 context");
                None
            }
        }
    }
}
