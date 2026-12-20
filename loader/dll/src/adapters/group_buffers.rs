/// The two game `MeshData` buffers of one mesh group, in a box of the loader whose address is the handle the
/// `GroupBook` keeps: `cut` takes the opaque and cut-out passes of every append, `blend` the blend passes, so the finish
/// can give each its own mesh (`BlockMeshParts`). `solid` stays true while every append gave each vertex full alpha.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GroupBuffers {
    pub cut: usize,
    pub blend: usize,
    pub solid: bool,
}

impl GroupBuffers {
    /// Boxes the buffers and gives the box's address, the handle of the group book.
    pub fn into_handle(self) -> usize {
        Box::into_raw(Box::new(self)).expose_provenance()
    }

    /// The box at `handle`.
    ///
    /// # Safety
    /// `handle` is a handle `into_handle` gave and `take` did not take; no other reference to the box lives; game thread.
    pub unsafe fn layout<'a>(handle: usize) -> &'a mut Self {
        // SAFETY: the caller's contract.
        unsafe { &mut *std::ptr::with_exposed_provenance_mut::<Self>(handle) }
    }

    /// Frees the box at `handle` and gives the buffers.
    ///
    /// # Safety
    /// `handle` is a handle `into_handle` gave, taken once.
    pub unsafe fn take(handle: usize) -> Self {
        // SAFETY: the caller's contract: the box `into_handle` leaked, freed here once.
        *unsafe { Box::from_raw(std::ptr::with_exposed_provenance_mut::<Self>(handle)) }
    }
}
