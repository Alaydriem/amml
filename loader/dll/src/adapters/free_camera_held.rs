use std::ffi::c_void;

use amml_msvc::SharedPtr;
use amml_runtime::FreeCameraBook;

use crate::CameraFovLayout;

/// What the free camera holds under its lock: which mod holds the free camera, which mod's field of view the game shows,
/// and the camera instruction packet the loader made in this world (one use of the game's control block), reused by every delivery until the world is left
/// or the holder is disabled.
pub struct FreeCameraHeld {
    pub book: FreeCameraBook,
    /// The mod whose field of view the game has now. It outlives the hold of the camera: a server instruction can take
    /// the camera and leave the field of view.
    pub fov_owner: Option<usize>,
    pub packet: Option<SharedPtr<c_void>>,
}

// SAFETY: the packet is used only under the adapter's lock, on the thread that holds it; the game's control block
// counts its uses with atomics, so the last use may be given back on any thread.
unsafe impl Send for FreeCameraHeld {}

impl FreeCameraHeld {
    pub fn new() -> Self {
        Self { book: FreeCameraBook::new(), fov_owner: None, packet: None }
    }

    /// The field of view part of an instruction that asks for `fov`: with none asked, the clear of an earlier one, or
    /// nothing when the game has its own.
    pub fn fov_part(&self, fov: Option<f32>) -> CameraFovLayout {
        match (fov, self.fov_owner) {
            (Some(fov), _) => CameraFovLayout::set(fov),
            (None, Some(_)) => CameraFovLayout::clear(),
            (None, None) => CameraFovLayout::default(),
        }
    }

    /// Gives the use of the kept packet back to the game; nothing when no packet is kept.
    pub fn drop_packet(&mut self) {
        if let Some(mut packet) = self.packet.take() {
            // SAFETY: the packet holds the one use the factory gave, which is given back once.
            unsafe { packet.release() };
        }
    }

    /// Forgets the kept packet without giving its use back, so no game code runs for it; for a game that stopped.
    pub fn forget_packet(&mut self) {
        self.packet = None;
    }
}

impl Default for FreeCameraHeld {
    fn default() -> Self {
        Self::new()
    }
}
