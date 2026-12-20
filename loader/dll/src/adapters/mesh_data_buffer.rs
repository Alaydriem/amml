use std::ops::Range;

use amml_msvc::{MsvcHeap, MsvcVec};

use crate::{GameVector, LoaderState, MeshDataLayout};

/// `void mce::MeshData::clear()`: rcx this, which it leaves with the mode, the bounds and the field flags reset (survey
/// section 7, row M9).
type ClearFn = unsafe extern "C" fn(*mut MeshDataLayout);
/// `mce::MeshData::~MeshData()`: rcx this; frees the vectors from +110h down (row M9).
type DtorFn = unsafe extern "C" fn(*mut MeshDataLayout);
/// `mce::MeshData& mce::MeshData::operator=(mce::MeshData&&)`: rcx this, rdx the source (row M9).
type MoveAssignFn = unsafe extern "C" fn(*mut MeshDataLayout, *mut MeshDataLayout) -> *mut MeshDataLayout;

/// The game `MeshData` buffers of the mesh groups: each is a box of the loader holding a `mce::MeshData` the loader built
/// as the game's constructor does (zeroed bytes, then the game's `clear`; 26.60 and later have no constructor function),
/// whose vectors grow on the game heap, so the game's destructor and move assignment work on it. The address of the box
/// is the handle the `GroupBook` keeps. A buffer is used on the game thread only.
pub struct MeshDataBuffer {
    clear: ClearFn,
    dtor: DtorFn,
    move_assign: MoveAssignFn,
}

impl MeshDataBuffer {
    // `mce::PrimitiveMode::TriangleList`.
    const TRIANGLE_LIST: u8 = 2;
    const QUAD: usize = 4;
    const INDICES_PER_QUAD: usize = 6;

    /// The buffer calls of this build from the resolved entries; `Err` names the first entry that is missing (a function
    /// entry of value 0 counts as missing).
    pub fn new(state: &LoaderState) -> Result<Self, &'static str> {
        let address = |name: &'static str| {
            state
                .resolve(name)
                .ok()
                .and_then(|value| usize::try_from(value).ok())
                .filter(|address| *address != 0)
                .ok_or(name)
        };
        // SAFETY: each address is the derived body of the named function, whose signature is the type it becomes
        // (argument registers read on both gate builds, survey section 7, row M9).
        unsafe {
            Ok(Self {
                clear: std::mem::transmute::<usize, ClearFn>(address("MeshData.clear")?),
                dtor: std::mem::transmute::<usize, DtorFn>(address("MeshData.dtor")?),
                move_assign: std::mem::transmute::<usize, MoveAssignFn>(address("MeshData.moveAssign")?),
            })
        }
    }

    /// A new empty buffer; gives its handle.
    pub fn make(&self) -> usize {
        // SAFETY: zeroed bytes are a valid `MeshDataLayout`: null vectors, zero floats and false flags.
        let data = unsafe { Box::<MeshDataLayout>::new_zeroed().assume_init() };
        let pointer = Box::into_raw(data);
        // SAFETY: the entry is `MeshData::clear`; the box is MeshData-sized and 8-aligned, cleared once.
        unsafe { (self.clear)(pointer) };
        pointer.expose_provenance()
    }

    /// The layout of the buffer at `handle`.
    ///
    /// # Safety
    /// `handle` is a handle `make` gave, not destroyed or finished since; no other reference to the buffer lives; game
    /// thread.
    pub unsafe fn layout<'a>(handle: usize) -> &'a mut MeshDataLayout {
        // SAFETY: the caller's contract.
        unsafe { &mut *std::ptr::with_exposed_provenance_mut::<MeshDataLayout>(handle) }
    }

    /// Destroys the buffer at `handle` with the game's destructor and frees its box.
    ///
    /// # Safety
    /// `handle` is a handle `make` gave, destroyed once; game thread.
    pub unsafe fn destroy(&self, handle: usize) {
        let pointer = std::ptr::with_exposed_provenance_mut::<MeshDataLayout>(handle);
        if pointer.is_null() {
            return;
        }
        // SAFETY: the entry is the destructor; the box holds a constructed buffer, destroyed here once, then freed.
        unsafe {
            (self.dtor)(pointer);
            drop(Box::from_raw(pointer));
        }
    }

    /// Moves every vector of the buffer at `handle` into `target` with the game's move assignment; the buffer is left
    /// empty (and is still to be destroyed).
    ///
    /// # Safety
    /// `handle` is a live buffer; `target` is a live `mce::MeshData` of the game; game thread.
    pub unsafe fn move_into(&self, handle: usize, target: *mut MeshDataLayout) {
        // SAFETY: the caller's contract: the entry is the move assignment, with a live target and source.
        unsafe { (self.move_assign)(target, std::ptr::with_exposed_provenance_mut(handle)) };
    }

    /// Adds every vertex field of `from` to the buffer at `handle`, with the bounds. False, with the buffer as it was,
    /// when `from` has indices of its own or a field that does not cover every vertex of the buffer and `from` together;
    /// false also when the game heap gives no block, and the caller then drops the group.
    ///
    /// # Safety
    /// `handle` is a live buffer whose vectors came from `heap`; `heap` is the game's allocator; game thread.
    pub unsafe fn add(heap: &MsvcHeap, handle: usize, from: &MeshDataLayout) -> bool {
        // SAFETY: passed on from the caller.
        unsafe { Self::add_range(heap, handle, from, 0..from.positions.len()) }
    }

    /// As `add`, for the vertices `range` of `from` only (an empty range adds nothing and gives true). False, with the
    /// buffer as it was, also for a range past the vertices of `from`.
    ///
    /// # Safety
    /// As `add`.
    pub unsafe fn add_range(heap: &MsvcHeap, handle: usize, from: &MeshDataLayout, range: Range<usize>) -> bool {
        // SAFETY: the caller's contract.
        let to = unsafe { Self::layout(handle) };
        let vertices = from.positions.len();
        if range.start > range.end || range.end > vertices || !from.indices.is_empty() {
            return false;
        }
        if range.is_empty() {
            return true;
        }
        let total = to.positions.len() + range.len();
        if !Self::fields_cover(to, from, vertices, total) {
            return false;
        }
        let unfilled = to.positions.is_empty();
        for axis in 0..3 {
            to.aabb[0][axis] = if unfilled { from.aabb[0][axis] } else { to.aabb[0][axis].min(from.aabb[0][axis]) };
            to.aabb[1][axis] = if unfilled { from.aabb[1][axis] } else { to.aabb[1][axis].max(from.aabb[1][axis]) };
        }
        for axis in 0..2 {
            to.uv_aabb[0][axis] =
                if unfilled { from.uv_aabb[0][axis] } else { to.uv_aabb[0][axis].min(from.uv_aabb[0][axis]) };
            to.uv_aabb[1][axis] =
                if unfilled { from.uv_aabb[1][axis] } else { to.uv_aabb[1][axis].max(from.uv_aabb[1][axis]) };
        }
        // SAFETY: the buffer's vectors were made by this loader's heap and grow only here, on the game heap the game's
        // destructor frees them to.
        let grown = unsafe {
            Self::extend(heap, &mut to.positions, &from.positions, &range)
                && Self::extend(heap, &mut to.normals, &from.normals, &range)
                && Self::extend(heap, &mut to.tangents, &from.tangents, &range)
                && Self::extend(heap, &mut to.colors, &from.colors, &range)
                && Self::extend(heap, &mut to.bone_id0s, &from.bone_id0s, &range)
                && to
                    .texture_uvs
                    .iter_mut()
                    .zip(&from.texture_uvs)
                    .all(|(to, from)| Self::extend(heap, to, from, &range))
                && Self::extend(heap, &mut to.pbr_texture_indices, &from.pbr_texture_indices, &range)
                && Self::extend(heap, &mut to.mers, &from.mers, &range)
                && Self::extend(heap, &mut to.geo_type, &from.geo_type, &range)
        };
        if !grown {
            return false;
        }
        for (enabled, more) in to.field_enabled.iter_mut().zip(from.field_enabled) {
            *enabled = *enabled || more;
        }
        true
    }

    /// Turns the quads of the buffer at `handle` into a triangle list with its own 32-bit index buffer, six indices a
    /// quad, each quad as two triangles that keep its vertex order so they face the way the quad-list meshes face. Gives
    /// the number of indices; false when the vertices are not whole quads or the game heap gives no block.
    ///
    /// # Safety
    /// As `add`.
    pub unsafe fn triangulate(heap: &MsvcHeap, handle: usize) -> Option<usize> {
        // SAFETY: the caller's contract.
        let data = unsafe { Self::layout(handle) };
        let vertices = data.positions.len();
        if !vertices.is_multiple_of(Self::QUAD) || !data.indices.is_empty() {
            return None;
        }
        let quads = vertices / Self::QUAD;
        // SAFETY: the buffer's vectors are on the game heap; the index vector is empty.
        unsafe {
            GameVector::extend_with(heap, &mut data.indices, quads * Self::INDICES_PER_QUAD, |index| {
                let first = (index / Self::INDICES_PER_QUAD * Self::QUAD) as u32;
                first + [0, 1, 2, 0, 2, 3][index % Self::INDICES_PER_QUAD]
            })
        }
        .ok()?;
        data.mode = Self::TRIANGLE_LIST;
        Some(data.indices.len())
    }

    /// Cuts every vertex field of `data` that holds a value for each of its vertices to its first `len` vertices; the
    /// blocks stay as they are (the game frees them). False, with `data` as it was, when `data` has indices, holds fewer
    /// than `len` vertices or has a field that covers some of its vertices only.
    pub fn truncate(data: &mut MeshDataLayout, len: usize) -> bool {
        let vertices = data.positions.len();
        let whole = |held: usize| held == 0 || held == vertices;
        let all_whole = whole(data.normals.len())
            && whole(data.tangents.len())
            && whole(data.colors.len())
            && whole(data.bone_id0s.len())
            && whole(data.pbr_texture_indices.len())
            && whole(data.mers.len())
            && whole(data.geo_type.len())
            && data.texture_uvs.iter().all(|uvs| whole(uvs.len()));
        if len > vertices || !data.indices.is_empty() || !all_whole {
            return false;
        }
        Self::cut(&mut data.positions, len);
        Self::cut(&mut data.normals, len);
        Self::cut(&mut data.tangents, len);
        Self::cut(&mut data.colors, len);
        Self::cut(&mut data.bone_id0s, len);
        for uvs in &mut data.texture_uvs {
            Self::cut(uvs, len);
        }
        Self::cut(&mut data.pbr_texture_indices, len);
        Self::cut(&mut data.mers, len);
        Self::cut(&mut data.geo_type, len);
        true
    }

    // Moves the end of a non-empty vector back to `len` elements.
    fn cut<T>(vec: &mut MsvcVec<T>, len: usize) {
        if vec.is_empty() {
            return;
        }
        let [first, _, end] = vec.raw_parts();
        // SAFETY: `len` is at most the vector's length (checked by `truncate`), so the new end lies inside its block; the
        // elements past it are plain data the game never reads again.
        unsafe { vec.set_raw_parts(first, first.add(len), end) };
    }

    // Appends the elements `range` of `from` to `to`; true for an empty `from` (a field the vertices do not have).
    //
    // Safety: as `add`.
    unsafe fn extend<T: Copy>(heap: &MsvcHeap, to: &mut MsvcVec<T>, from: &MsvcVec<T>, range: &Range<usize>) -> bool {
        let items = from.as_slice();
        if items.is_empty() {
            return true;
        }
        let Some(items) = items.get(range.clone()) else { return false };
        // SAFETY: passed on from the caller.
        unsafe { GameVector::extend_with(heap, to, items.len(), |index| items[index]) }.is_ok()
    }

    // A field some parts fill and others do not would give later vertices another vertex's value.
    fn fields_cover(to: &MeshDataLayout, from: &MeshDataLayout, vertices: usize, total: usize) -> bool {
        let added = total - to.positions.len();
        let covers = |had: usize, more: usize| Self::covers(had, more, vertices, added, total);
        covers(to.normals.len(), from.normals.len())
            && covers(to.tangents.len(), from.tangents.len())
            && covers(to.colors.len(), from.colors.len())
            && covers(to.bone_id0s.len(), from.bone_id0s.len())
            && covers(to.pbr_texture_indices.len(), from.pbr_texture_indices.len())
            && covers(to.mers.len(), from.mers.len())
            && covers(to.geo_type.len(), from.geo_type.len())
            && to.texture_uvs.iter().zip(&from.texture_uvs).all(|(to, from)| covers(to.len(), from.len()))
    }

    // `more` holds the field for none or all of the `vertices` of the source, and the buffer's `had` and the `added`
    // vertices taken from it together hold it for none or for all of `total` vertices.
    fn covers(had: usize, more: usize, vertices: usize, added: usize, total: usize) -> bool {
        if more != 0 && more != vertices {
            return false;
        }
        let held = had + if more == 0 { 0 } else { added };
        held == 0 || held == total
    }
}
