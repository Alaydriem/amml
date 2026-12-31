use crate::{ActorUniqueId, FaceRead, FaceRevision, PlayerFacesTable, Registry};

/// Player faces from whatever mod provides `player.faces`.
///
/// A `FaceRevision` is valid only for the provider that gave it. After `ProviderGone` for the name,
/// drop this value, every revision and the pixels copied with them, and ask again on
/// `ProviderReady`.
#[derive(Clone, Copy)]
pub struct PlayerFaces {
    table: &'static PlayerFacesTable,
}

impl PlayerFaces {
    /// The width and height of a face in pixels.
    pub const SIDE: usize = 32;
    /// The bytes of one face, RGBA8.
    pub const BYTES: usize = Self::SIDE * Self::SIDE * 4;
    /// The registry name of the table.
    pub const NAME: &'static str = "player.faces";

    /// `None` when no mod provides faces.
    pub fn require(registry: &Registry) -> Option<Self> {
        registry.require::<PlayerFacesTable>().map(|table| Self { table })
    }

    /// Copies the face of `actor` to `out` as 32x32 RGBA8, row by row, alpha not premultiplied,
    /// unless its revision is still `known`. Any thread may call this.
    ///
    /// `out` holds the face only after `Copied`; after `Off` its content is not defined.
    pub fn read(&self, actor: ActorUniqueId, known: Option<FaceRevision>, out: &mut [u8; Self::BYTES]) -> FaceRead {
        let known = known.map_or(0, |FaceRevision(revision)| revision.get());
        let mut revision = 0;
        // SAFETY: `out` holds `BYTES` initialised bytes and `revision` is a live local; both are
        // borrowed exclusively for the call. The table is a static of a DLL that is never unmapped.
        #[allow(unsafe_code)]
        let status = unsafe { (self.table.read)(actor.0, known, out.as_mut_ptr(), Self::BYTES, &mut revision) };
        FaceRead::from_status(status, revision, known != 0)
    }
}
