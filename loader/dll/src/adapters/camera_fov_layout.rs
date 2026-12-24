use std::mem::offset_of;

/// The game's `CameraInstruction::mFieldOfView` (14h bytes): an optional `FovInstruction` (the field of view, whether it
/// clears the field of view, the ease time and the ease type), then the engaged byte and its padding. Every member is
/// trivially copyable, so a whole value is written over the game's. Zero is a disengaged optional.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CameraFovLayout {
    pub fov: f32,       // 0x00 mFov (degrees)
    pub clear: u32,     // 0x04 mFovClear byte, then padding
    pub ease_time: f32, // 0x08 mFovEaseTime
    pub ease_type: i32, // 0x0C mFovEaseType (0 linear)
    pub engaged: u32,   // 0x10 engaged byte, then padding
}

impl CameraFovLayout {
    /// The field of view `fov` in degrees, at once.
    pub fn set(fov: f32) -> Self {
        Self { fov, engaged: 1, ..Self::default() }
    }

    /// Gives the game its own field of view back, at once.
    pub fn clear() -> Self {
        Self { clear: 1, engaged: 1, ..Self::default() }
    }
}

const _: () = assert!(offset_of!(CameraFovLayout, engaged) == 0x10);
const _: () = assert!(size_of::<CameraFovLayout>() == 0x14);
