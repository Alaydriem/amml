use std::ffi::c_void;
use std::ptr::NonNull;

use windows::Win32::Foundation::E_OUTOFMEMORY;
use windows::Win32::Graphics::Direct3D12::{
    D3D12_HEAP_FLAG_NONE, D3D12_HEAP_PROPERTIES, D3D12_HEAP_TYPE_READBACK, D3D12_PLACED_SUBRESOURCE_FOOTPRINT,
    D3D12_RANGE, D3D12_RESOURCE_DESC, D3D12_RESOURCE_DIMENSION_BUFFER, D3D12_RESOURCE_STATE_COPY_DEST,
    D3D12_TEXTURE_LAYOUT_ROW_MAJOR, ID3D12Device, ID3D12Resource,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_SAMPLE_DESC;

use super::PixelConverter;

/// A buffer in the read-back heap that holds one picture of a given size and format, mapped for as long as it lives.
pub struct ReadbackBuffer {
    resource: ID3D12Resource,
    start: NonNull<u8>,
    footprint: D3D12_PLACED_SUBRESOURCE_FOOTPRINT,
    // The bytes of the rows, the last one without its padding.
    len: usize,
}

// SAFETY: an `ID3D12Resource` may be used and released on any thread, and `start` points into its mapping, which
// lives as long as the resource. The CPU only reads through it.
unsafe impl Send for ReadbackBuffer {}
// SAFETY: as above.
unsafe impl Sync for ReadbackBuffer {}

impl ReadbackBuffer {
    /// A buffer for a copy of a texture like `source`, which has one sample and 4 bytes per pixel.
    pub(crate) fn new(device: &ID3D12Device, source: &D3D12_RESOURCE_DESC) -> windows::core::Result<Self> {
        let mut footprint = D3D12_PLACED_SUBRESOURCE_FOOTPRINT::default();
        let mut total = 0;
        // SAFETY: the description and the out pointers live for the call.
        unsafe {
            device.GetCopyableFootprints(source, 0, 1, 0, Some(&mut footprint), None, None, Some(&mut total));
        }
        let desc = D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
            Width: total,
            Height: 1,
            DepthOrArraySize: 1,
            MipLevels: 1,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
            ..Default::default()
        };
        let heap = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_READBACK, ..Default::default() };
        let mut made: Option<ID3D12Resource> = None;
        // SAFETY: the descriptions and the out pointer live for the call.
        unsafe {
            device.CreateCommittedResource(
                &heap,
                D3D12_HEAP_FLAG_NONE,
                &desc,
                D3D12_RESOURCE_STATE_COPY_DEST,
                None,
                &mut made,
            )
        }?;
        let resource = made.ok_or_else(|| windows::core::Error::from(E_OUTOFMEMORY))?;
        let row = footprint.Footprint.Width as usize * PixelConverter::BYTES_PER_PIXEL;
        let rows_before_last = (footprint.Footprint.Height as usize).saturating_sub(1);
        let len = rows_before_last * footprint.Footprint.RowPitch as usize + row;
        let mut mapped: *mut c_void = std::ptr::null_mut();
        let read = D3D12_RANGE { Begin: 0, End: len };
        // SAFETY: the resource is a live read-back buffer and the range and out pointer live for the call.
        unsafe { resource.Map(0, Some(&read), Some(&mut mapped)) }?;
        let start = NonNull::new(mapped.cast::<u8>()).ok_or_else(|| windows::core::Error::from(E_OUTOFMEMORY))?;
        Ok(Self { resource, start, footprint, len })
    }

    pub(crate) fn resource(&self) -> &ID3D12Resource {
        &self.resource
    }

    /// Where the picture lies in the buffer.
    pub(crate) fn footprint(&self) -> D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
        self.footprint
    }

    pub(crate) fn holds(&self, source: &D3D12_RESOURCE_DESC) -> bool {
        u64::from(self.footprint.Footprint.Width) == source.Width
            && self.footprint.Footprint.Height == source.Height
            && self.footprint.Footprint.Format == source.Format
    }

    /// The rows of the picture.
    ///
    /// # Safety
    /// The GPU has finished the copy into this buffer and records no other one while the slice lives.
    pub(crate) unsafe fn rows(&self) -> &[u8] {
        // SAFETY: the mapping holds `len` bytes for the life of the resource, and the caller promises that nothing
        // writes them.
        unsafe { std::slice::from_raw_parts(self.start.as_ptr(), self.len) }
    }
}
