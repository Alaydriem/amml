use crate::{AmmlStatus, AmmlStr};

/// One biome tint, as a mod gives it to `AmmlRenderTable::set_biome_tint`: the full name of the biome (for example
/// `minecraft:lush_caves`), the colour (red, green, blue) its blocks take, where its lines are drawn and their colour.
/// A block the game colours itself (a tint method other than none and water) takes the colour at its own brightness;
/// every other block is multiplied by it.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct AmmlBiomeTint {
    pub size: u32,
    pub color: [u8; 3],
    /// `LINES_FLAT` or `LINES_GRID`.
    pub lines: u8,
    /// The colour of the lines: red, green, blue.
    pub line_color: [u8; 3],
    pub biome: AmmlStr,
}

impl AmmlBiomeTint {
    /// `size` of a v1 biome tint. A literal, so it keeps its meaning when a later version adds fields.
    pub const SIZE_V1: u32 = 32;
    /// Lines around the flat areas of the biome: where the biome or the surface ends.
    pub const LINES_FLAT: u8 = 0;
    /// Lines along the block edges at multiples of four blocks.
    pub const LINES_GRID: u8 = 1;
    /// The most bytes a biome name has.
    pub const MAX_NAME: usize = 128;
}

const _: () = {
    assert!(core::mem::size_of::<AmmlBiomeTint>() == AmmlBiomeTint::SIZE_V1 as usize);
    assert!(core::mem::offset_of!(AmmlBiomeTint, color) == 4);
    assert!(core::mem::offset_of!(AmmlBiomeTint, lines) == 7);
    assert!(core::mem::offset_of!(AmmlBiomeTint, line_color) == 8);
    assert!(core::mem::offset_of!(AmmlBiomeTint, biome) == 16);
};

/// Sets the biome tint of `module`; a null `tint` clears it, and does nothing for a mod that holds none. The world is
/// built again after each change; the same tint again does nothing. One mod holds the tint at a time (`REFUSED` for a
/// second). Game thread only (`REFUSED` elsewhere, `NOT_READY` before the first frame). A `tint` whose `size` is below
/// `AmmlBiomeTint::SIZE_V1`, whose name is empty or over `AmmlBiomeTint::MAX_NAME` bytes or whose line style is unknown
/// gives `INVALID_ARGUMENT`. Area `render.biome_tint`.
pub type RenderSetBiomeTintFn = unsafe extern "C" fn(module: AmmlStr, tint: *const AmmlBiomeTint) -> AmmlStatus;
