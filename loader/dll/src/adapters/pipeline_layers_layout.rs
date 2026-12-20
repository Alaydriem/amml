use std::mem::offset_of;

/// Mirror of the pipeline bake's layer map (`BlockPipelineLayers.ctor`, an MSVC `unordered_map`, 40h bytes): the load
/// factor, the node list (head node and size), the bucket vector, the mask and the bucket count. The loader keeps one
/// per world in its own memory; the game heap holds its nodes and buckets.
#[repr(C)]
pub struct PipelineLayersLayout {
    pub load_factor: f32,    // 0x00
    _pad: u32,               // 0x04
    pub head: usize,         // 0x08
    pub size: usize,         // 0x10
    pub buckets: [usize; 3], // 0x18
    pub mask: usize,         // 0x30
    pub max_index: usize,    // 0x38
}

impl PipelineLayersLayout {
    /// An unbuilt map, for `BlockPipelineLayers.ctor` to build in place.
    pub fn zeroed() -> Self {
        Self { load_factor: 0.0, _pad: 0, head: 0, size: 0, buckets: [0; 3], mask: 0, max_index: 0 }
    }
}

const _: () = assert!(offset_of!(PipelineLayersLayout, head) == 0x08);
const _: () = assert!(offset_of!(PipelineLayersLayout, buckets) == 0x18);
const _: () = assert!(size_of::<PipelineLayersLayout>() == 0x40);
