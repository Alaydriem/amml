use windows::Win32::Graphics::Direct3D12::{ID3D12CommandAllocator, ID3D12GraphicsCommandList};

/// The command allocator and list of one place in the frame ring.
pub struct FrameSlot {
    pub allocator: ID3D12CommandAllocator,
    pub list: ID3D12GraphicsCommandList,
    /// The number of the last frame submitted from this slot; 0 for none.
    pub number: u64,
}
