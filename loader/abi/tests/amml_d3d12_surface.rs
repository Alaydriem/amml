use core::mem::{offset_of, size_of};

use amml_abi::AmmlD3d12Surface;

#[test]
fn a_v1_d3d12_surface_is_72_bytes_at_fixed_offsets() {
    assert_eq!(AmmlD3d12Surface::SIZE_V1, 72);
    assert_eq!(size_of::<AmmlD3d12Surface>(), 72);
    let offsets = [
        offset_of!(AmmlD3d12Surface, size),
        offset_of!(AmmlD3d12Surface, version),
        offset_of!(AmmlD3d12Surface, width),
        offset_of!(AmmlD3d12Surface, height),
        offset_of!(AmmlD3d12Surface, format),
        offset_of!(AmmlD3d12Surface, device_epoch),
        offset_of!(AmmlD3d12Surface, device),
        offset_of!(AmmlD3d12Surface, list),
        offset_of!(AmmlD3d12Surface, target),
        offset_of!(AmmlD3d12Surface, frame),
        offset_of!(AmmlD3d12Surface, completed),
    ];
    assert_eq!(offsets, [0, 4, 8, 12, 16, 24, 32, 40, 48, 56, 64]);
}
