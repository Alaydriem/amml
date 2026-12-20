use std::mem::offset_of;

use crate::MeshDataLayout;

/// Mirror of a node of the pipeline bake's layer map (`BlockPipelineLayers.ctor`): an MSVC `std::list` node of 190h
/// bytes that holds one render layer and its `mce::MeshData`, then a vector the loader does not read. The map's
/// destructor (`BlockPipelineLayers.dtorList`) frees the nodes.
#[repr(C)]
pub struct PipelineLayerNodeLayout {
    pub next: usize,               // 0x000
    pub prev: usize,               // 0x008
    pub layer: u8,                 // 0x010
    _pad: [u8; 7],                 // 0x011
    pub mesh_data: MeshDataLayout, // 0x018
    _items: [usize; 3],            // 0x178
}

impl PipelineLayerNodeLayout {
    /// The node size the bake frees (`FUN_1500e0ec0(node, 400)`, 26.70 and 26.71).
    pub const SIZE: usize = 0x190;
}

const _: () = assert!(offset_of!(PipelineLayerNodeLayout, layer) == 0x10);
const _: () = assert!(offset_of!(PipelineLayerNodeLayout, mesh_data) == 0x18);
const _: () = assert!(size_of::<PipelineLayerNodeLayout>() == PipelineLayerNodeLayout::SIZE);
