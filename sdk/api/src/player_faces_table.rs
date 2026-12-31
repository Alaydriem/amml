use std::num::NonZeroU64;
use std::panic::{AssertUnwindSafe, catch_unwind};

use crate::{ActorUniqueId, FaceProvider, FaceRead, FaceRevision, PanicText, PlayerFaces, Provided};

/// The `player.faces` table as it crosses between two mod DLLs.
///
/// `read(actor, known, out, len, revision)` takes the revision the caller has, or 0 for none. It
/// gives 0 when it wrote the face to `out` and its revision to `revision`, 1 when the face is
/// unchanged, 2 when there is no face and 3 when the provider is off. A null pointer or a `len`
/// below `PlayerFaces::BYTES` gives 3 and writes nothing. `out` points to `len` initialised bytes.
#[repr(C)]
pub struct PlayerFacesTable {
    pub size: u32,
    pub version: u32,
    pub read: unsafe extern "C" fn(i64, u64, *mut u8, usize, *mut u64) -> u32,
}

impl PlayerFacesTable {
    /// The table that answers from `P`.
    pub const fn of<P: FaceProvider>() -> Self {
        Self {
            size: std::mem::size_of::<Self>() as u32,
            version: <Self as Provided>::MINOR as u32,
            read: Self::answer::<P>,
        }
    }

    /// # Safety
    /// `out` is null or points to `len` initialised bytes, and `revision` is null or points to a
    /// `u64`; both are writable and nothing else uses them during the call.
    #[allow(unsafe_code)]
    unsafe extern "C" fn answer<P: FaceProvider>(
        actor: i64,
        known: u64,
        out: *mut u8,
        len: usize,
        revision: *mut u64,
    ) -> u32 {
        if out.is_null() || revision.is_null() || len < PlayerFaces::BYTES {
            return FaceRead::OFF;
        }
        // SAFETY: `out` is not null and holds at least `PlayerFaces::BYTES` bytes, checked above;
        // the caller gives exclusive use of them for the call.
        let out = unsafe { &mut *out.cast::<[u8; PlayerFaces::BYTES]>() };
        let known = NonZeroU64::new(known).map(FaceRevision);
        let read = match catch_unwind(AssertUnwindSafe(|| P::face(ActorUniqueId(actor), known, out))) {
            Ok(read) => read,
            Err(payload) => {
                // The table has no logger.
                PanicText::consume(payload, |_| {});
                FaceRead::Off
            }
        };
        if let FaceRead::Copied(FaceRevision(copied)) = read {
            // SAFETY: `revision` is not null, checked above, and the caller gives it for writing.
            unsafe { revision.write(copied.get()) };
        }
        read.status()
    }
}

// SAFETY: `PlayerFacesTable` is `#[repr(C)]` and starts with `size, version`.
#[allow(unsafe_code)]
unsafe impl Provided for PlayerFacesTable {
    const NAME: &'static str = PlayerFaces::NAME;
    const MAJOR: u16 = 1;
    const MINOR: u16 = 0;
}
