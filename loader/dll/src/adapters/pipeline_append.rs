use amml_msvc::{MsvcHeap, MsvcVec};
use amml_runtime::{FieldFill, MeshPost};

use crate::{GameVector, MeshDataLayout};

/// Appends a pipeline layer mesh to an open quad list as plain quads: the corners `MeshPost::quad_corners` gives for its
/// primitive mode and indices, each per-vertex field filled as `MeshPost::field_fill` decides (the source's values, a
/// neutral value, or left as it is), so every field of the list stays whole and the list keeps no indices.
pub struct PipelineAppend;

impl PipelineAppend {
    // The neutral values of a field the source mesh does not have: a white colour, an up normal, no tangent, bone 0, UV
    // (0, 0), no PBR texture, no MERS, geometry type 0.
    const COLOR: u32 = 0xFFFF_FFFF;
    const NORMAL: [f32; 4] = [0.0, 1.0, 0.0, 0.0];

    /// Appends the quads of `from` to `to`; gives the vertices appended. `None`, with `to` as it was, when `to` holds
    /// indices, `from` has a primitive shape `MeshPost::quad_corners` does not know, or the game heap gives no block.
    ///
    /// # Safety
    /// Every vector of `to` came from `heap` (or is null); `heap` is the game's allocator; `from` is a live mesh.
    pub unsafe fn append(heap: &MsvcHeap, to: &mut MeshDataLayout, from: &MeshDataLayout) -> Option<usize> {
        if !to.indices.is_empty() {
            return None;
        }
        let vertices = from.positions.len();
        let corners = MeshPost::quad_corners(from.mode, from.indices.as_slice(), vertices)?;
        let base = to.positions.len();
        let total = base + corners.len();
        let fill = |held: usize, source: usize| MeshPost::field_fill(held, base, source, vertices);
        let plans = [
            fill(to.normals.len(), from.normals.len()),
            fill(to.tangents.len(), from.tangents.len()),
            fill(to.colors.len(), from.colors.len()),
            fill(to.bone_id0s.len(), from.bone_id0s.len()),
            fill(to.texture_uvs[0].len(), from.texture_uvs[0].len()),
            fill(to.texture_uvs[1].len(), from.texture_uvs[1].len()),
            fill(to.texture_uvs[2].len(), from.texture_uvs[2].len()),
            fill(to.pbr_texture_indices.len(), from.pbr_texture_indices.len()),
            fill(to.mers.len(), from.mers.len()),
            fill(to.geo_type.len(), from.geo_type.len()),
        ];
        // SAFETY: passed on from the caller; every vector that grows gets its room first, so no append fails part way.
        unsafe {
            let room = Self::reserve(heap, &mut to.positions, FieldFill::Gather, total)
                && Self::reserve(heap, &mut to.normals, plans[0], total)
                && Self::reserve(heap, &mut to.tangents, plans[1], total)
                && Self::reserve(heap, &mut to.colors, plans[2], total)
                && Self::reserve(heap, &mut to.bone_id0s, plans[3], total)
                && Self::reserve(heap, &mut to.texture_uvs[0], plans[4], total)
                && Self::reserve(heap, &mut to.texture_uvs[1], plans[5], total)
                && Self::reserve(heap, &mut to.texture_uvs[2], plans[6], total)
                && Self::reserve(heap, &mut to.pbr_texture_indices, plans[7], total)
                && Self::reserve(heap, &mut to.mers, plans[8], total)
                && Self::reserve(heap, &mut to.geo_type, plans[9], total);
            if !room {
                return None;
            }
            Self::extend(heap, &mut to.positions, &from.positions, FieldFill::Gather, &corners, [0.0; 3]);
            Self::extend(heap, &mut to.normals, &from.normals, plans[0], &corners, Self::NORMAL);
            Self::extend(heap, &mut to.tangents, &from.tangents, plans[1], &corners, [0.0; 4]);
            Self::extend(heap, &mut to.colors, &from.colors, plans[2], &corners, Self::COLOR);
            Self::extend(heap, &mut to.bone_id0s, &from.bone_id0s, plans[3], &corners, 0);
            for (uv, plan) in [plans[4], plans[5], plans[6]].into_iter().enumerate() {
                Self::extend(heap, &mut to.texture_uvs[uv], &from.texture_uvs[uv], plan, &corners, [0.0; 2]);
            }
            Self::extend(heap, &mut to.pbr_texture_indices, &from.pbr_texture_indices, plans[7], &corners, 0);
            Self::extend(heap, &mut to.mers, &from.mers, plans[8], &corners, 0);
            Self::extend(heap, &mut to.geo_type, &from.geo_type, plans[9], &corners, 0);
        }
        for (enabled, more) in to.field_enabled.iter_mut().zip(from.field_enabled) {
            *enabled = *enabled || more;
        }
        Some(corners.len())
    }

    // Makes room for `total` elements in a field that grows.
    //
    // Safety: as `append`.
    unsafe fn reserve<T: Copy>(heap: &MsvcHeap, vec: &mut MsvcVec<T>, plan: FieldFill, total: usize) -> bool {
        // SAFETY: passed on from the caller.
        plan == FieldFill::Skip || unsafe { GameVector::reserve(heap, vec, total) }.is_ok()
    }

    // Appends one value per corner: the source's value at the corner's vertex, or `neutral`.
    //
    // Safety: as `append`, with the room reserved.
    unsafe fn extend<T: Copy>(
        heap: &MsvcHeap,
        to: &mut MsvcVec<T>,
        from: &MsvcVec<T>,
        plan: FieldFill,
        corners: &[u32],
        neutral: T,
    ) {
        let source = from.as_slice();
        let value = |index: usize| match plan {
            FieldFill::Gather => {
                corners.get(index).and_then(|corner| source.get(*corner as usize)).copied().unwrap_or(neutral)
            }
            FieldFill::Neutral | FieldFill::Skip => neutral,
        };
        if plan != FieldFill::Skip {
            // SAFETY: passed on from the caller; the room is reserved.
            let _ = unsafe { GameVector::extend_with(heap, to, corners.len(), value) };
        }
    }
}
