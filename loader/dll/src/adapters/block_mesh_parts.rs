/// The game meshes of one block mesh of the book, in a box of the loader whose address is the handle the book keeps.
///
/// `first` holds the opaque and cut-out passes of the build, or its blend passes when it drew no other pass; `second`
/// holds the blend passes when the build drew both kinds, else 0. `first_alpha_test` is true when `first` holds no blend
/// pass and every vertex has full alpha: it then draws with the alpha-test material, which discards a clear texel, so a
/// leaf hole writes no depth and hides nothing behind it. A blend part draws with the blend-block material.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlockMeshParts {
    pub first: usize,
    pub second: usize,
    pub first_alpha_test: bool,
}

impl BlockMeshParts {
    /// Boxes the parts and gives the box's address, the handle of the mesh book.
    pub fn into_handle(self) -> usize {
        Box::into_raw(Box::new(self)).expose_provenance()
    }

    /// The parts of the box at `handle`.
    ///
    /// # Safety
    /// `handle` is a handle `into_handle` gave and `take` did not take.
    pub unsafe fn read(handle: usize) -> Self {
        // SAFETY: the caller's contract: a live box of parts.
        unsafe { *std::ptr::with_exposed_provenance::<Self>(handle) }
    }

    /// Frees the box at `handle` and gives its parts.
    ///
    /// # Safety
    /// `handle` is a handle `into_handle` gave, taken once.
    pub unsafe fn take(handle: usize) -> Self {
        // SAFETY: the caller's contract: the box `into_handle` leaked, freed here once.
        *unsafe { Box::from_raw(std::ptr::with_exposed_provenance_mut::<Self>(handle)) }
    }
}
