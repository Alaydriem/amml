use core::mem::{offset_of, size_of};

use amml_abi::AmmlOverlayTable;

#[test]
fn a_v3_overlay_table_is_96_bytes_and_keeps_every_v2_offset() {
    assert_eq!(AmmlOverlayTable::SIZE_V2, 80);
    assert_eq!(AmmlOverlayTable::SIZE_V3, 96);
    assert_eq!(size_of::<AmmlOverlayTable>(), 96);
    let offsets = [
        offset_of!(AmmlOverlayTable, size),
        offset_of!(AmmlOverlayTable, version),
        offset_of!(AmmlOverlayTable, screenshot),
        offset_of!(AmmlOverlayTable, open_capture),
        offset_of!(AmmlOverlayTable, capture_take),
        offset_of!(AmmlOverlayTable, capture_give_back),
        offset_of!(AmmlOverlayTable, capture_free_slots),
        offset_of!(AmmlOverlayTable, close_capture),
        offset_of!(AmmlOverlayTable, present_count),
        offset_of!(AmmlOverlayTable, copy_back_buffer),
        offset_of!(AmmlOverlayTable, prepare_surface),
        offset_of!(AmmlOverlayTable, prepare_d3d12),
        offset_of!(AmmlOverlayTable, copy_back_buffer_d3d12),
    ];
    assert_eq!(offsets, [0, 4, 8, 16, 24, 32, 40, 48, 56, 64, 72, 80, 88]);
}

#[test]
#[allow(unsafe_code)]
fn a_v2_overlay_table_reads_with_no_d3d12_functions() {
    // Every byte past the claimed size is set, so a read past it would give a function.
    let mut bytes = vec![0xFFu8; size_of::<AmmlOverlayTable>()];
    bytes[..4].copy_from_slice(&AmmlOverlayTable::SIZE_V2.to_le_bytes());

    // SAFETY: the buffer holds a whole table with non-null function values; none is called.
    let read = unsafe { AmmlOverlayTable::read(bytes.as_ptr().cast()) }.unwrap();

    assert!(read.prepare_surface.is_some());
    assert!(read.prepare_d3d12.is_none());
    assert!(read.copy_back_buffer_d3d12.is_none());
}
