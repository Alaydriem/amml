// The WARP device, its list and the readback are D3D12 calls.
#![allow(unsafe_code)]

use std::mem::ManuallyDrop;

use amml_api::amml_abi::{AmmlD3d12Surface, AmmlDrawSurface};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_11_0;
use windows::Win32::Graphics::Direct3D12::{
    D3D12_COMMAND_LIST_TYPE_DIRECT, D3D12_COMMAND_QUEUE_DESC, D3D12_CPU_DESCRIPTOR_HANDLE, D3D12_DESCRIPTOR_HEAP_DESC,
    D3D12_DESCRIPTOR_HEAP_TYPE_RTV, D3D12_FENCE_FLAG_NONE, D3D12_HEAP_FLAG_NONE, D3D12_HEAP_PROPERTIES,
    D3D12_HEAP_TYPE, D3D12_HEAP_TYPE_DEFAULT, D3D12_HEAP_TYPE_READBACK, D3D12_PLACED_SUBRESOURCE_FOOTPRINT,
    D3D12_RANGE, D3D12_RESOURCE_BARRIER, D3D12_RESOURCE_BARRIER_0, D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES,
    D3D12_RESOURCE_BARRIER_TYPE_TRANSITION, D3D12_RESOURCE_DESC, D3D12_RESOURCE_DIMENSION_BUFFER,
    D3D12_RESOURCE_DIMENSION_TEXTURE2D, D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET, D3D12_RESOURCE_FLAG_NONE,
    D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_STATE_COPY_SOURCE, D3D12_RESOURCE_STATE_RENDER_TARGET,
    D3D12_RESOURCE_STATES, D3D12_RESOURCE_TRANSITION_BARRIER, D3D12_SUBRESOURCE_FOOTPRINT, D3D12_TEXTURE_COPY_LOCATION,
    D3D12_TEXTURE_COPY_LOCATION_0, D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT, D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
    D3D12_TEXTURE_LAYOUT_ROW_MAJOR, D3D12CreateDevice, ID3D12CommandAllocator, ID3D12CommandList, ID3D12CommandQueue,
    ID3D12DescriptorHeap, ID3D12Device, ID3D12Fence, ID3D12GraphicsCommandList, ID3D12PipelineState, ID3D12Resource,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_FORMAT_UNKNOWN, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIAdapter, IDXGIFactory4};
use windows::core::Interface;

/// A WARP D3D12 device with one render target texture, cleared to zero, and an open command list, standing in for the
/// game's back buffer and the loader's list in the `FramePresent` events a test raises.
pub struct WarpD3d12Surface {
    device: ID3D12Device,
    queue: ID3D12CommandQueue,
    allocator: ID3D12CommandAllocator,
    list: ID3D12GraphicsCommandList,
    texture: ID3D12Resource,
    _views: ID3D12DescriptorHeap,
    view: D3D12_CPU_DESCRIPTOR_HANDLE,
    fence: ID3D12Fence,
}

impl WarpD3d12Surface {
    pub const SIDE: u32 = 256;
    // One row of `SIDE` RGBA pixels, already a multiple of the 256 byte pitch a copy needs.
    const PITCH: u32 = Self::SIDE * 4;

    pub fn new() -> Self {
        // SAFETY: the factory and the adapter are live, and the out pointer is a live local.
        let device = unsafe {
            let factory: IDXGIFactory4 = CreateDXGIFactory1().unwrap();
            let adapter: IDXGIAdapter = factory.EnumWarpAdapter().unwrap();
            let mut device: Option<ID3D12Device> = None;
            D3D12CreateDevice(&adapter, D3D_FEATURE_LEVEL_11_0, &mut device).unwrap();
            device.unwrap()
        };
        let queue_desc = D3D12_COMMAND_QUEUE_DESC { Type: D3D12_COMMAND_LIST_TYPE_DIRECT, ..Default::default() };
        let heap_desc = D3D12_DESCRIPTOR_HEAP_DESC {
            Type: D3D12_DESCRIPTOR_HEAP_TYPE_RTV,
            NumDescriptors: 1,
            ..Default::default()
        };
        // SAFETY: the descriptions live for the calls; the objects belong to the device.
        let (queue, allocator, views, fence) = unsafe {
            (
                device.CreateCommandQueue::<ID3D12CommandQueue>(&queue_desc).unwrap(),
                device.CreateCommandAllocator::<ID3D12CommandAllocator>(D3D12_COMMAND_LIST_TYPE_DIRECT).unwrap(),
                device.CreateDescriptorHeap::<ID3D12DescriptorHeap>(&heap_desc).unwrap(),
                device.CreateFence::<ID3D12Fence>(0, D3D12_FENCE_FLAG_NONE).unwrap(),
            )
        };
        // SAFETY: the allocator is live and the list starts with no pipeline state.
        let list: ID3D12GraphicsCommandList = unsafe {
            device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &allocator, None::<&ID3D12PipelineState>)
        }
        .unwrap();
        let texture = Self::resource(
            &device,
            D3D12_HEAP_TYPE_DEFAULT,
            D3D12_RESOURCE_STATE_RENDER_TARGET,
            &D3D12_RESOURCE_DESC {
                Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
                Width: u64::from(Self::SIDE),
                Height: Self::SIDE,
                DepthOrArraySize: 1,
                MipLevels: 1,
                Format: DXGI_FORMAT_R8G8B8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Flags: D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET,
                ..Default::default()
            },
        );
        // SAFETY: the heap, the texture and the list are live; the view goes to the heap's one descriptor.
        let view = unsafe {
            let view = views.GetCPUDescriptorHandleForHeapStart();
            device.CreateRenderTargetView(&texture, None, view);
            list.ClearRenderTargetView(view, &[0.0; 4], None);
            view
        };
        Self { device, queue, allocator, list, texture, _views: views, view, fence }
    }

    /// The surface a loader lends on the D3D12 path: the size and format, no object.
    pub fn lent() -> AmmlDrawSurface {
        AmmlDrawSurface {
            size: AmmlDrawSurface::SIZE_V1,
            version: 1,
            width: Self::SIDE,
            height: Self::SIDE,
            format: DXGI_FORMAT_R8G8B8A8_UNORM.0 as u32,
            wrapped: 1,
            _reserved: [0; 3],
            device_epoch: 1,
            device: std::ptr::null_mut(),
            context: std::ptr::null_mut(),
            target: std::ptr::null_mut(),
            back_buffer: std::ptr::null_mut(),
        }
    }

    pub fn surface(&self) -> AmmlD3d12Surface {
        AmmlD3d12Surface {
            size: AmmlD3d12Surface::SIZE_V1,
            version: 1,
            width: Self::SIDE,
            height: Self::SIDE,
            format: DXGI_FORMAT_R8G8B8A8_UNORM.0 as u32,
            _reserved: 0,
            device_epoch: 1,
            device: self.device.as_raw(),
            list: self.list.as_raw(),
            target: self.view.ptr,
            frame: 1,
            completed: 0,
        }
    }

    /// Runs what the list holds and gives the RGBA pixel at (`x`, `y`) of the texture; the list is open again after.
    pub fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        let size = u64::from(Self::PITCH) * u64::from(Self::SIDE);
        let readback = Self::resource(
            &self.device,
            D3D12_HEAP_TYPE_READBACK,
            D3D12_RESOURCE_STATE_COPY_DEST,
            &D3D12_RESOURCE_DESC {
                Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
                Width: size,
                Height: 1,
                DepthOrArraySize: 1,
                MipLevels: 1,
                Format: DXGI_FORMAT_UNKNOWN,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
                Flags: D3D12_RESOURCE_FLAG_NONE,
                ..Default::default()
            },
        );
        let from = D3D12_TEXTURE_COPY_LOCATION {
            pResource: Self::borrowed(&self.texture),
            Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
        };
        let to = D3D12_TEXTURE_COPY_LOCATION {
            pResource: Self::borrowed(&readback),
            Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                PlacedFootprint: D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
                    Offset: 0,
                    Footprint: D3D12_SUBRESOURCE_FOOTPRINT {
                        Format: DXGI_FORMAT_R8G8B8A8_UNORM,
                        Width: Self::SIDE,
                        Height: Self::SIDE,
                        Depth: 1,
                        RowPitch: Self::PITCH,
                    },
                },
            },
        };
        let target = D3D12_RESOURCE_STATE_RENDER_TARGET;
        let source = D3D12_RESOURCE_STATE_COPY_SOURCE;
        let mut pixel = [0u8; 4];
        // SAFETY: every object is live until the fence is reached below; the barriers give the texture back as it
        // was; the readback buffer holds `size` bytes and is mapped only while the pixel is copied out.
        unsafe {
            self.list.ResourceBarrier(&[Self::barrier(&self.texture, target, source)]);
            self.list.CopyTextureRegion(&to, 0, 0, 0, &from, None);
            self.list.ResourceBarrier(&[Self::barrier(&self.texture, source, target)]);
            self.list.Close().unwrap();
            self.queue.ExecuteCommandLists(&[Some(self.list.cast::<ID3D12CommandList>().unwrap())]);
            let value = self.fence.GetCompletedValue() + 1;
            self.queue.Signal(&self.fence, value).unwrap();
            // A null event makes the call wait for the value.
            self.fence.SetEventOnCompletion(value, HANDLE::default()).unwrap();
            let mut data = std::ptr::null_mut();
            readback.Map(0, None, Some(&mut data)).unwrap();
            let at = (y * Self::PITCH + x * 4) as usize;
            pixel.copy_from_slice(std::slice::from_raw_parts(data.cast::<u8>().add(at), 4));
            readback.Unmap(0, Some(&D3D12_RANGE { Begin: 0, End: 0 }));
            self.allocator.Reset().unwrap();
            self.list.Reset(&self.allocator, None::<&ID3D12PipelineState>).unwrap();
        }
        pixel
    }

    fn resource(
        device: &ID3D12Device,
        heap: D3D12_HEAP_TYPE,
        state: D3D12_RESOURCE_STATES,
        desc: &D3D12_RESOURCE_DESC,
    ) -> ID3D12Resource {
        let heap = D3D12_HEAP_PROPERTIES { Type: heap, ..Default::default() };
        let mut resource = None;
        // SAFETY: the descriptions and the out pointer are live locals.
        unsafe { device.CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, desc, state, None, &mut resource) }
            .unwrap();
        resource.unwrap()
    }

    // A pointer to `resource` without a reference, for the structures that do not release it.
    fn borrowed(resource: &ID3D12Resource) -> ManuallyDrop<Option<ID3D12Resource>> {
        // SAFETY: the copy is never released (`ManuallyDrop`) and is used only while `resource` is live.
        ManuallyDrop::new(Some(unsafe { std::mem::transmute_copy(resource) }))
    }

    fn barrier(
        resource: &ID3D12Resource,
        before: D3D12_RESOURCE_STATES,
        after: D3D12_RESOURCE_STATES,
    ) -> D3D12_RESOURCE_BARRIER {
        D3D12_RESOURCE_BARRIER {
            Type: D3D12_RESOURCE_BARRIER_TYPE_TRANSITION,
            Flags: Default::default(),
            Anonymous: D3D12_RESOURCE_BARRIER_0 {
                Transition: ManuallyDrop::new(D3D12_RESOURCE_TRANSITION_BARRIER {
                    pResource: Self::borrowed(resource),
                    Subresource: D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES,
                    StateBefore: before,
                    StateAfter: after,
                }),
            },
        }
    }
}
