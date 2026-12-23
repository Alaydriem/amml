use std::sync::Arc;
use std::thread;

use windows::Win32::Foundation::E_ILLEGAL_METHOD_CALL;
use windows::Win32::Graphics::Direct3D12::{
    D3D12_COMMAND_LIST_TYPE_DIRECT, D3D12_CPU_DESCRIPTOR_HANDLE, D3D12_DESCRIPTOR_HEAP_DESC,
    D3D12_DESCRIPTOR_HEAP_TYPE_RTV, D3D12_FENCE_FLAG_NONE, D3D12_RESOURCE_STATE_PRESENT,
    D3D12_RESOURCE_STATE_RENDER_TARGET, ID3D12CommandAllocator, ID3D12CommandList, ID3D12CommandQueue,
    ID3D12DebugDevice, ID3D12DescriptorHeap, ID3D12Device, ID3D12Fence, ID3D12GraphicsCommandList, ID3D12PipelineState,
    ID3D12Resource,
};
use windows::Win32::Graphics::Dxgi::{IDXGISwapChain, IDXGISwapChain3};
use windows::core::Interface;

use super::{D3d12Frame, FrameSlot, GpuProgress, OpenError};

/// The command lists of the D3D12 frames and the fence that tells when the GPU is done with each. A slot is free when
/// the GPU has finished the frame last submitted from it; `open` never waits. Slots are made when first needed.
///
/// Dropped while the GPU still runs a frame, or while a frame is open, the ring leaks that frame's allocator and list
/// instead of releasing them.
/// Dropped on a removed device with the debug layer on, it leaks those of every slot it submitted from, and the fence.
pub struct FrameRing {
    device: ID3D12Device,
    queue: ID3D12CommandQueue,
    progress: Arc<GpuProgress>,
    fence: ID3D12Fence,
    // One render target view for each slot.
    views: ID3D12DescriptorHeap,
    view_step: usize,
    slots: Vec<FrameSlot>,
    // The slot of the frame opened last.
    opened: usize,
}

impl FrameRing {
    /// The most frames the GPU may have at one time.
    pub const SLOTS: usize = 8;

    pub fn new(
        device: &ID3D12Device,
        queue: &ID3D12CommandQueue,
        progress: Arc<GpuProgress>,
    ) -> windows::core::Result<FrameRing> {
        let desc = D3D12_DESCRIPTOR_HEAP_DESC {
            Type: D3D12_DESCRIPTOR_HEAP_TYPE_RTV,
            NumDescriptors: Self::SLOTS as u32,
            ..Default::default()
        };
        // SAFETY: the device is live and `desc` lives for the call.
        let views: ID3D12DescriptorHeap = unsafe { device.CreateDescriptorHeap(&desc) }?;
        // SAFETY: the device is live.
        let view_step = unsafe { device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_RTV) } as usize;
        // SAFETY: the device is live.
        let fence: ID3D12Fence = unsafe { device.CreateFence(progress.last_submitted(), D3D12_FENCE_FLAG_NONE) }?;
        progress.attach(fence.clone());
        Ok(Self {
            device: device.clone(),
            queue: queue.clone(),
            progress,
            fence,
            views,
            view_step,
            slots: Vec::with_capacity(Self::SLOTS),
            opened: 0,
        })
    }

    /// The slots made so far.
    pub fn allocators(&self) -> usize {
        self.slots.len()
    }

    /// Opens the list of a free slot with the current back buffer of `chain` as render target. `Full` when the GPU
    /// still has a frame of every slot; `Failed` with the reason on a removed device, and while a frame of this ring's
    /// progress is open.
    pub fn open(&mut self, chain: &IDXGISwapChain) -> Result<D3d12Frame, OpenError> {
        if self.progress.is_open() {
            return Err(windows::core::Error::from(E_ILLEGAL_METHOD_CALL).into());
        }
        // SAFETY: the device is live.
        unsafe { self.device.GetDeviceRemovedReason() }?;
        let index = self.free_slot()?;
        let chain: IDXGISwapChain3 = chain.cast()?;
        // SAFETY: the chain is live and the index is its own.
        let back_buffer: ID3D12Resource = unsafe { chain.GetBuffer(chain.GetCurrentBackBufferIndex()) }?;
        // SAFETY: the resource is live.
        let desc = unsafe { back_buffer.GetDesc() };
        // SAFETY: the heap is live.
        let start = unsafe { self.views.GetCPUDescriptorHandleForHeapStart() };
        let target = D3D12_CPU_DESCRIPTOR_HANDLE { ptr: start.ptr + index * self.view_step };
        let slot = &mut self.slots[index];
        // SAFETY: the GPU has finished the frame last submitted from this slot, and its list is not recording.
        unsafe { slot.allocator.Reset() }?;
        // SAFETY: the list is not recording and the allocator was just reset.
        unsafe { slot.list.Reset(&slot.allocator, None::<&ID3D12PipelineState>) }?;
        let list = slot.list.clone();
        // SAFETY: the buffer and the heap entry are of this device; the entry is not in use by an open list.
        unsafe { self.device.CreateRenderTargetView(&back_buffer, None, target) };
        D3d12Frame::record_transition(
            &list,
            &back_buffer,
            D3D12_RESOURCE_STATE_PRESENT,
            D3D12_RESOURCE_STATE_RENDER_TARGET,
        );
        self.opened = index;
        self.progress.frame_opened(thread::current().id());
        Ok(D3d12Frame::new(
            self.device.clone(),
            list,
            target,
            back_buffer,
            &desc,
            self.progress.last_submitted() + 1,
            index,
            self.progress.clone(),
        ))
    }

    /// Gives the back buffer back to the present state, sends the list to the queue and gives the frame's number. On
    /// an error from `Close` the frame is dropped.
    pub fn submit(&mut self, mut frame: D3d12Frame) -> windows::core::Result<u64> {
        D3d12Frame::record_transition(
            frame.list(),
            frame.back_buffer(),
            D3D12_RESOURCE_STATE_RENDER_TARGET,
            D3D12_RESOURCE_STATE_PRESENT,
        );
        // SAFETY: the list is open.
        unsafe { frame.list().Close() }.inspect_err(|_| frame.abandon())?;
        let list: ID3D12CommandList = frame.list().cast()?;
        let number = frame.number();
        // SAFETY: the list is closed and of the queue's device.
        unsafe { self.queue.ExecuteCommandLists(&[Some(list)]) };
        // The slot stays busy also when the signal fails, since the queue already has its list.
        self.slots[frame.slot()].number = number;
        // SAFETY: the queue and the fence are live.
        let signaled = unsafe { self.queue.Signal(&self.fence, number) };
        frame.finish(number);
        signaled.map(|()| number)
    }

    /// Drops `frame`: nothing of it reaches the queue.
    pub fn discard(&mut self, frame: D3d12Frame) {
        drop(frame);
    }

    // The first free slot, made now when every one made so far is busy.
    fn free_slot(&mut self) -> Result<usize, OpenError> {
        let completed = self.progress.completed();
        if let Some(index) = self.slots.iter().position(|slot| slot.number <= completed) {
            return Ok(index);
        }
        if self.slots.len() == Self::SLOTS {
            return Err(OpenError::Full);
        }
        // SAFETY: the device is live.
        let allocator: ID3D12CommandAllocator =
            unsafe { self.device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT) }?;
        let list = Self::list(&self.device, &allocator)?;
        // SAFETY: a new list is open; slots keep closed lists.
        unsafe { list.Close() }?;
        self.slots.push(FrameSlot { allocator, list, number: 0 });
        Ok(self.slots.len() - 1)
    }

    fn list(
        device: &ID3D12Device,
        allocator: &ID3D12CommandAllocator,
    ) -> windows::core::Result<ID3D12GraphicsCommandList> {
        // SAFETY: the allocator is live and the list starts with no pipeline state.
        unsafe { device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, allocator, None::<&ID3D12PipelineState>) }
    }
}

impl Drop for FrameRing {
    fn drop(&mut self) {
        let open = self.progress.is_open().then_some(self.opened);
        // Read before the removed state: a removed device reports every frame as finished, so a removal between the two
        // reads would otherwise release busy slots.
        let finished = self.progress.completed();
        // SAFETY: the device is live.
        let removed = unsafe { self.device.GetDeviceRemovedReason() }.is_err();
        // A removed device reports every frame as finished while D3D12 may still be ending the work, and the debug
        // layer then reads what was released. Without the layer all is released: a game cannot make a new device while
        // anything holds the removed one.
        let held = removed && self.device.cast::<ID3D12DebugDevice>().is_ok();
        let completed = match (removed, held) {
            (_, true) => 0,
            (true, false) => u64::MAX,
            (false, false) => finished,
        };
        if held {
            std::mem::forget(self.fence.clone());
        }
        for (index, slot) in self.slots.drain(..).enumerate() {
            if slot.number > completed || open == Some(index) {
                std::mem::forget(slot);
            }
        }
    }
}
