use std::sync::Once;

use windows::Win32::Foundation::{HANDLE, HWND};
use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_11_0;
use windows::Win32::Graphics::Direct3D12::{
    D3D12_COMMAND_LIST_TYPE_DIRECT, D3D12_COMMAND_QUEUE_DESC, D3D12_DESCRIPTOR_HEAP_DESC,
    D3D12_DESCRIPTOR_HEAP_TYPE_RTV, D3D12_FENCE_FLAG_NONE, D3D12_HEAP_FLAG_NONE, D3D12_HEAP_PROPERTIES,
    D3D12_HEAP_TYPE, D3D12_HEAP_TYPE_READBACK, D3D12_MESSAGE, D3D12_MESSAGE_SEVERITY_CORRUPTION,
    D3D12_MESSAGE_SEVERITY_ERROR, D3D12_PLACED_SUBRESOURCE_FOOTPRINT, D3D12_RANGE, D3D12_RESOURCE_BARRIER,
    D3D12_RESOURCE_BARRIER_0, D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES, D3D12_RESOURCE_BARRIER_TYPE_TRANSITION,
    D3D12_RESOURCE_DESC, D3D12_RESOURCE_DIMENSION_BUFFER, D3D12_RESOURCE_DIMENSION_TEXTURE2D,
    D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_STATE_COPY_SOURCE, D3D12_RESOURCE_STATE_GENERIC_READ,
    D3D12_RESOURCE_STATE_PRESENT, D3D12_RESOURCE_STATE_RENDER_TARGET, D3D12_RESOURCE_STATES,
    D3D12_RESOURCE_TRANSITION_BARRIER, D3D12_SUBRESOURCE_FOOTPRINT, D3D12_TEXTURE_COPY_LOCATION,
    D3D12_TEXTURE_COPY_LOCATION_0, D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT, D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
    D3D12_TEXTURE_LAYOUT_ROW_MAJOR, D3D12CreateDevice, D3D12GetDebugInterface, ID3D12CommandAllocator,
    ID3D12CommandList, ID3D12CommandQueue, ID3D12Debug, ID3D12DescriptorHeap, ID3D12Device, ID3D12Device5, ID3D12Fence,
    ID3D12GraphicsCommandList, ID3D12InfoQueue, ID3D12PipelineState, ID3D12Resource,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_FORMAT_UNKNOWN, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, DXGI_PRESENT, DXGI_SWAP_CHAIN_DESC1, DXGI_SWAP_CHAIN_FLAG, DXGI_SWAP_EFFECT_FLIP_DISCARD,
    DXGI_USAGE_RENDER_TARGET_OUTPUT, IDXGIAdapter, IDXGIFactory4, IDXGIOutput, IDXGISwapChain1, IDXGISwapChain3,
};
use windows::core::{HRESULT, IUnknown, Interface};

use super::{SwapWindow, TestWindow};

/// A hidden window with a WARP D3D12 device, a DIRECT queue and a flip swap chain of two `SwapWindow::SIZE` square
/// buffers. `submit` runs an empty command list on the queue, as the game does before its first Present.
pub struct D3d12Window {
    pub chain: IDXGISwapChain1,
    list: ID3D12GraphicsCommandList,
    _allocator: ID3D12CommandAllocator,
    fence: ID3D12Fence,
    pub queue: ID3D12CommandQueue,
    device: ID3D12Device,
    _window: TestWindow,
}

impl D3d12Window {
    pub fn new() -> Self {
        Self::on_window(TestWindow::new(SwapWindow::SIZE, SwapWindow::SIZE))
    }

    /// Drops the chain, the queue and the device, then makes new ones on the same window, as a game that rebuilds its
    /// renderer. A window takes one flip chain at a time, so this fails while anything holds the old chain.
    pub fn rebuild(self) -> Self {
        let Self { chain, list, _allocator, fence, queue, device, _window } = self;
        drop((chain, list, _allocator, fence, queue, device));
        Self::on_window(_window)
    }

    /// Drops the chain, the queue and the device and gives the window back.
    pub fn into_window(self) -> TestWindow {
        let Self { chain, list, _allocator, fence, queue, device, _window } = self;
        drop((chain, list, _allocator, fence, queue, device));
        _window
    }

    pub fn hwnd(&self) -> HWND {
        self._window.hwnd
    }

    /// Clears the back buffer to `colour` on the game's queue, as a game that draws its frame.
    pub fn clear(&self, colour: &[f32; 4]) {
        // SAFETY: the device is live.
        let allocator: ID3D12CommandAllocator =
            unsafe { self.device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT) }.unwrap();
        // SAFETY: the allocator is live and the list starts with no pipeline state.
        let list: ID3D12GraphicsCommandList = unsafe {
            self.device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &allocator, None::<&ID3D12PipelineState>)
        }
        .unwrap();
        let heap = D3D12_DESCRIPTOR_HEAP_DESC {
            Type: D3D12_DESCRIPTOR_HEAP_TYPE_RTV,
            NumDescriptors: 1,
            ..Default::default()
        };
        // SAFETY: `heap` lives for the call.
        let views: ID3D12DescriptorHeap = unsafe { self.device.CreateDescriptorHeap(&heap) }.unwrap();
        // SAFETY: the heap is live.
        let view = unsafe { views.GetCPUDescriptorHandleForHeapStart() };
        let buffer = self.back_buffer();
        let present = D3D12_RESOURCE_STATE_PRESENT;
        let target = D3D12_RESOURCE_STATE_RENDER_TARGET;
        // SAFETY: the buffer, the view and the list are live, and the barriers give the buffer back as it was.
        unsafe {
            self.device.CreateRenderTargetView(&buffer, None, view);
            list.ResourceBarrier(&[Self::barrier(&buffer, present, target)]);
            list.ClearRenderTargetView(view, colour, None);
            list.ResourceBarrier(&[Self::barrier(&buffer, target, present)]);
            list.Close().unwrap();
            self.queue.ExecuteCommandLists(&[Some(list.cast::<ID3D12CommandList>().unwrap())]);
        }
        self.wait();
    }

    /// As `new`, with the D3D12 debug layer on where Windows has it, for `debug_errors`. Call it before any other
    /// device of the process is made.
    pub fn with_debug_layer() -> Self {
        Self::enable_debug_layer();
        Self::new()
    }

    // Once: turning the layer on removes the devices that exist.
    fn enable_debug_layer() {
        static ENABLE: Once = Once::new();
        ENABLE.call_once(|| {
            let mut debug: Option<ID3D12Debug> = None;
            // SAFETY: the out pointer is a local.
            if unsafe { D3D12GetDebugInterface(&mut debug) }.is_ok()
                && let Some(debug) = debug
            {
                // SAFETY: the interface is live.
                unsafe { debug.EnableDebugLayer() };
            }
        });
    }

    /// A device, queue and chain of their own on `window`, which no other flip chain may hold.
    pub fn on_window(window: TestWindow) -> Self {
        // SAFETY: a factory takes no input.
        let factory: IDXGIFactory4 = unsafe { CreateDXGIFactory1() }.unwrap();
        // SAFETY: the factory is live.
        let adapter: IDXGIAdapter = unsafe { factory.EnumWarpAdapter() }.unwrap();
        let mut device: Option<ID3D12Device> = None;
        // SAFETY: the adapter is live and the out pointer is a local.
        unsafe { D3D12CreateDevice(&adapter.cast::<IUnknown>().unwrap(), D3D_FEATURE_LEVEL_11_0, &mut device) }
            .unwrap();
        let device = device.unwrap();
        let desc = D3D12_COMMAND_QUEUE_DESC { Type: D3D12_COMMAND_LIST_TYPE_DIRECT, ..Default::default() };
        // SAFETY: `desc` lives for the call.
        let queue: ID3D12CommandQueue = unsafe { device.CreateCommandQueue(&desc) }.unwrap();
        // SAFETY: the device is live.
        let allocator: ID3D12CommandAllocator =
            unsafe { device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT) }.unwrap();
        // SAFETY: the allocator is live and the list starts with no pipeline state.
        let list: ID3D12GraphicsCommandList = unsafe {
            device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &allocator, None::<&ID3D12PipelineState>)
        }
        .unwrap();
        // SAFETY: the list is open.
        unsafe { list.Close() }.unwrap();
        // SAFETY: the device is live.
        let fence: ID3D12Fence = unsafe { device.CreateFence(0, D3D12_FENCE_FLAG_NONE) }.unwrap();
        let chain_desc = DXGI_SWAP_CHAIN_DESC1 {
            Width: SwapWindow::SIZE,
            Height: SwapWindow::SIZE,
            Format: DXGI_FORMAT_R8G8B8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: 2,
            SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
            ..Default::default()
        };
        // SAFETY: the queue and window are live and `chain_desc` lives for the call.
        let chain =
            unsafe { factory.CreateSwapChainForHwnd(&queue, window.hwnd, &chain_desc, None, None::<&IDXGIOutput>) }
                .unwrap();
        Self { chain, list, _allocator: allocator, fence, queue, device, _window: window }
    }

    pub fn device(&self) -> &ID3D12Device {
        &self.device
    }

    /// The error and corruption messages of the debug layer so far; none where Windows has no debug layer.
    pub fn debug_errors(&self) -> Vec<String> {
        let Ok(queue) = self.device.cast::<ID3D12InfoQueue>() else {
            return Vec::new();
        };
        let mut errors = Vec::new();
        // SAFETY: the queue is live.
        for index in 0..unsafe { queue.GetNumStoredMessages() } {
            let mut length = 0;
            // SAFETY: with no message buffer the call writes the length only.
            let _ = unsafe { queue.GetMessage(index, None, &mut length) };
            let mut bytes = vec![0u64; length.div_ceil(8)];
            let message = bytes.as_mut_ptr().cast::<D3D12_MESSAGE>();
            // SAFETY: `bytes` holds `length` bytes, aligned for a message.
            unsafe { queue.GetMessage(index, Some(message), &mut length) }.unwrap();
            // SAFETY: the call filled the message.
            let message = unsafe { &*message };
            if message.Severity == D3D12_MESSAGE_SEVERITY_ERROR || message.Severity == D3D12_MESSAGE_SEVERITY_CORRUPTION
            {
                // SAFETY: the description has the given length, with its closing zero, inside `bytes`.
                let text = unsafe { std::slice::from_raw_parts(message.pDescription, message.DescriptionByteLength) };
                errors.push(String::from_utf8_lossy(text).trim_end_matches('\0').to_string());
            }
        }
        errors
    }

    /// Makes the queue wait until the returned fence reaches 1.
    pub fn block_queue(&self) -> ID3D12Fence {
        // SAFETY: the device is live.
        let gate: ID3D12Fence = unsafe { self.device.CreateFence(0, D3D12_FENCE_FLAG_NONE) }.unwrap();
        // SAFETY: the queue and the fence are live.
        unsafe { self.queue.Wait(&gate, 1) }.unwrap();
        gate
    }

    /// The buffer the next Present shows.
    pub fn back_buffer(&self) -> ID3D12Resource {
        let chain: IDXGISwapChain3 = self.chain.cast().unwrap();
        // SAFETY: the chain is live and the index is its own.
        unsafe { chain.GetBuffer(chain.GetCurrentBackBufferIndex()) }.unwrap()
    }

    /// The references held on `resource`, this one included.
    pub fn references(resource: &ID3D12Resource) -> u32 {
        let unknown: IUnknown = resource.cast().unwrap();
        // SAFETY: the object is live, and the reference added is released at once.
        unsafe {
            (unknown.vtable().AddRef)(unknown.as_raw());
            (unknown.vtable().Release)(unknown.as_raw())
        }
    }

    /// A buffer of `bytes` on a heap of `heap`.
    pub fn buffer(&self, bytes: u64, heap: D3D12_HEAP_TYPE) -> ID3D12Resource {
        let desc = D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
            Width: bytes,
            Height: 1,
            DepthOrArraySize: 1,
            MipLevels: 1,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
            ..Default::default()
        };
        let state = if heap == D3D12_HEAP_TYPE_READBACK {
            D3D12_RESOURCE_STATE_COPY_DEST
        } else {
            D3D12_RESOURCE_STATE_GENERIC_READ
        };
        self.resource(heap, &desc, state)
    }

    /// A square texture of the chain's format with one mip, in the `COPY_DEST` state.
    pub fn texture(&self, size: u32, heap: D3D12_HEAP_TYPE) -> ID3D12Resource {
        let desc = D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
            Width: u64::from(size),
            Height: size,
            DepthOrArraySize: 1,
            MipLevels: 1,
            Format: DXGI_FORMAT_R8G8B8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            ..Default::default()
        };
        self.resource(heap, &desc, D3D12_RESOURCE_STATE_COPY_DEST)
    }

    /// The first pixel of a back buffer, after the queue has run everything.
    pub fn pixel(&self, buffer: &ID3D12Resource) -> [u8; 4] {
        self.read_pixel(buffer, D3D12_RESOURCE_STATE_PRESENT)
    }

    /// The first pixel of a texture in the `COPY_DEST` state, after the queue has run everything.
    pub fn pixel_of_copy(&self, texture: &ID3D12Resource) -> [u8; 4] {
        self.read_pixel(texture, D3D12_RESOURCE_STATE_COPY_DEST)
    }

    fn resource(
        &self,
        heap: D3D12_HEAP_TYPE,
        desc: &D3D12_RESOURCE_DESC,
        state: D3D12_RESOURCE_STATES,
    ) -> ID3D12Resource {
        let heap = D3D12_HEAP_PROPERTIES { Type: heap, ..Default::default() };
        let mut made: Option<ID3D12Resource> = None;
        // SAFETY: the descriptions and the out pointer live for the call.
        unsafe { self.device.CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, desc, state, None, &mut made) }
            .unwrap();
        made.unwrap()
    }

    fn read_pixel(&self, source: &ID3D12Resource, state: D3D12_RESOURCE_STATES) -> [u8; 4] {
        let row = 256;
        let readback = self.buffer(u64::from(row * SwapWindow::SIZE), D3D12_HEAP_TYPE_READBACK);
        // SAFETY: the device is live.
        let allocator: ID3D12CommandAllocator =
            unsafe { self.device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT) }.unwrap();
        // SAFETY: the allocator is live and the list starts with no pipeline state.
        let list: ID3D12GraphicsCommandList = unsafe {
            self.device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &allocator, None::<&ID3D12PipelineState>)
        }
        .unwrap();
        let footprint = D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
            Offset: 0,
            Footprint: D3D12_SUBRESOURCE_FOOTPRINT {
                Format: DXGI_FORMAT_R8G8B8A8_UNORM,
                Width: SwapWindow::SIZE,
                Height: SwapWindow::SIZE,
                Depth: 1,
                RowPitch: row,
            },
        };
        // SAFETY: both locations borrow a live resource without a reference of their own, the list is open, and the
        // barriers give the source back in the state it was in.
        unsafe {
            list.ResourceBarrier(&[Self::barrier(source, state, D3D12_RESOURCE_STATE_COPY_SOURCE)]);
            let from = D3D12_TEXTURE_COPY_LOCATION {
                pResource: std::mem::transmute_copy(source),
                Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
                Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
            };
            let to = D3D12_TEXTURE_COPY_LOCATION {
                pResource: std::mem::transmute_copy(&readback),
                Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
                Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { PlacedFootprint: footprint },
            };
            list.CopyTextureRegion(&to, 0, 0, 0, &from, None);
            list.ResourceBarrier(&[Self::barrier(source, D3D12_RESOURCE_STATE_COPY_SOURCE, state)]);
            list.Close().unwrap();
            self.queue.ExecuteCommandLists(&[Some(list.cast::<ID3D12CommandList>().unwrap())]);
        }
        self.wait();
        let mut mapped = std::ptr::null_mut();
        let mut pixel = [0; 4];
        // SAFETY: a readback buffer maps, holds at least one pixel and the GPU is done with it.
        unsafe {
            readback.Map(0, Some(&D3D12_RANGE { Begin: 0, End: 4 }), Some(&mut mapped)).unwrap();
            std::ptr::copy_nonoverlapping(mapped.cast::<u8>(), pixel.as_mut_ptr(), 4);
            readback.Unmap(0, Some(&D3D12_RANGE { Begin: 0, End: 0 }));
        }
        pixel
    }

    fn barrier(
        resource: &ID3D12Resource,
        before: D3D12_RESOURCE_STATES,
        after: D3D12_RESOURCE_STATES,
    ) -> D3D12_RESOURCE_BARRIER {
        D3D12_RESOURCE_BARRIER {
            Type: D3D12_RESOURCE_BARRIER_TYPE_TRANSITION,
            Anonymous: D3D12_RESOURCE_BARRIER_0 {
                Transition: std::mem::ManuallyDrop::new(D3D12_RESOURCE_TRANSITION_BARRIER {
                    // SAFETY: the pointer is borrowed and never released through this copy.
                    pResource: unsafe { std::mem::transmute_copy(resource) },
                    Subresource: D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES,
                    StateBefore: before,
                    StateAfter: after,
                }),
            },
            ..Default::default()
        }
    }

    pub fn submit(&self) {
        let lists = [Some(self.list.cast::<ID3D12CommandList>().unwrap())];
        // SAFETY: the list is closed and live.
        unsafe { self.queue.ExecuteCommandLists(&lists) };
    }

    /// Presents; the result is not checked, since a hidden window may report itself occluded.
    pub fn present(&self) {
        let _ = self.present_result();
    }

    /// Presents and gives the result.
    pub fn present_result(&self) -> HRESULT {
        // SAFETY: the chain is live.
        unsafe { self.chain.Present(0, DXGI_PRESENT(0)) }
    }

    /// Waits for the queue to finish, then resizes, as a D3D12 game must.
    pub fn resize(&self, width: u32, height: u32) -> windows::core::Result<()> {
        self.wait();
        // SAFETY: the chain is live; 0 buffers and an unknown format keep what the chain has.
        unsafe { self.chain.ResizeBuffers(0, width, height, DXGI_FORMAT_UNKNOWN, DXGI_SWAP_CHAIN_FLAG(0)) }
    }

    /// Waits until the queue has run everything sent to it.
    pub fn wait(&self) {
        // SAFETY: the fence and queue are live; a null event makes the wait block.
        unsafe {
            let value = self.fence.GetCompletedValue() + 1;
            self.queue.Signal(&self.fence, value).unwrap();
            self.fence.SetEventOnCompletion(value, HANDLE::default()).unwrap();
        }
    }

    /// Removes the device, as a driver reset does; the next Present reports `DXGI_ERROR_DEVICE_REMOVED`.
    pub fn remove_device(&self) {
        let device: ID3D12Device5 = self.device.cast().unwrap();
        // SAFETY: the device is live.
        unsafe { device.RemoveDevice() };
    }
}
