use amml_msvc::MsvcVec;

use crate::TessellatorLayout;

// The three pointers of a game vector and the size of its elements.
type Column = (*mut [*mut u8; 3], usize);

/// The vectors of a game tessellator that hold values for its vertices or quads, whatever the fields a build fills: a
/// copy of a block at the end of the mesh is changed quad by quad and cut short through them. No vector grows here.
///
/// The value is good while the tessellator lives and nothing else holds a borrow of it.
pub(crate) struct MeshColumns {
    columns: [Column; Self::COUNT],
}

impl MeshColumns {
    /// The vectors of the mesh data without the indices, and the faces.
    pub(crate) const COUNT: usize = 12;
    /// The faces, which hold one element for a quad.
    pub(crate) const FACES: usize = 11;

    pub(crate) fn of(list: &mut TessellatorLayout) -> Self {
        let data = &mut list.mesh_data;
        let [first, second, third] = &mut data.texture_uvs;
        Self {
            columns: [
                Self::column(&mut data.positions),
                Self::column(&mut data.normals),
                Self::column(&mut data.tangents),
                Self::column(&mut data.colors),
                Self::column(&mut data.bone_id0s),
                Self::column(first),
                Self::column(second),
                Self::column(third),
                Self::column(&mut data.pbr_texture_indices),
                Self::column(&mut data.mers),
                Self::column(&mut data.geo_type),
                Self::column(&mut list.faces),
            ],
        }
    }

    fn column<T>(vec: &mut MsvcVec<T>) -> Column {
        const { assert!(size_of::<MsvcVec<T>>() == size_of::<[*mut u8; 3]>()) };
        (std::ptr::from_mut(vec).cast(), size_of::<T>())
    }

    /// The elements each vector holds.
    ///
    /// # Safety
    /// The tessellator of `of` is live and not borrowed.
    pub(crate) unsafe fn lens(&self) -> [usize; Self::COUNT] {
        self.columns.map(|(words, size)| {
            // SAFETY: the function's contract; a game vector is its three pointers.
            let [first, last, _] = unsafe { words.read() };
            (last.addr() - first.addr()) / size
        })
    }

    /// Copies, in each vector, the elements of the quad `quad` of the block that starts at `block` over those of the quad
    /// `slot` of the copy that starts at `copy`; a quad has `each` elements.
    ///
    /// # Safety
    /// As `lens`, and both quads lie inside each vector.
    pub(crate) unsafe fn copy_quad(
        &self,
        each: &[usize; Self::COUNT],
        (block, quad): (&[usize; Self::COUNT], usize),
        (copy, slot): (&[usize; Self::COUNT], usize),
    ) {
        for (at, (words, size)) in self.columns.iter().enumerate() {
            if each[at] == 0 {
                continue;
            }
            // SAFETY: the function's contract; the two ranges may be the same one.
            unsafe {
                let [first, _, _] = words.read();
                let from = first.add((block[at] + quad * each[at]) * size);
                let to = first.add((copy[at] + slot * each[at]) * size);
                std::ptr::copy(from, to, each[at] * size);
            }
        }
    }

    /// Cuts each vector to `lens`; the elements need no drop and the room stays.
    ///
    /// # Safety
    /// As `lens`, and no vector holds fewer elements than its `lens`.
    pub(crate) unsafe fn truncate(&self, lens: &[usize; Self::COUNT]) {
        for ((words, size), len) in self.columns.iter().zip(lens) {
            // SAFETY: the function's contract.
            unsafe {
                let [first, _, end] = words.read();
                if !first.is_null() {
                    words.write([first, first.add(len * size), end]);
                }
            }
        }
    }
}
