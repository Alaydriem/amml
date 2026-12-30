use crate::{ActorUniqueId, FaceRead, FaceRevision, PlayerFaces};

/// The mod side of the `player.faces` table. Publish it with
/// `static TABLE: PlayerFacesTable = PlayerFacesTable::of::<MyProvider>();` and
/// `ctx.registry().provide(&TABLE)`.
pub trait FaceProvider: 'static {
    /// Writes the face of `actor` to `out` as 32x32 RGBA8, row by row, alpha not premultiplied.
    /// Gives `Unchanged` and leaves `out` alone when `known` is the revision of the face now.
    ///
    /// The provider gives a new revision for each change of the pixels and never uses a revision
    /// again for other pixels, also after the provider was turned off and on. A provider that is
    /// turned off gives `Off`.
    ///
    /// Any thread may call this, so it must not call the game or wait for work. A panic is caught
    /// and reads as `Off`.
    fn face(actor: ActorUniqueId, known: Option<FaceRevision>, out: &mut [u8; PlayerFaces::BYTES]) -> FaceRead;
}
