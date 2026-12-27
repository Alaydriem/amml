use amml_abi::{AmmlBiomeTint, AmmlRenderTable, AmmlStr};

use crate::{ApiError, BiomeTintSpec, TintLines};

/// The loader-owned biome tint of the terrain (`Area::RENDER_BIOME_TINT`): the blocks of one biome are drawn in a
/// colour, with lines of a second colour on whole opaque cubes and on leaves. A leaf face that looks into leaves or a
/// whole cube has no line. The loader builds the world again after each change, some chunks in each frame. Water keeps
/// its own colour. Visual only.
///
/// One mod holds the tint at a time. The tint stays over a world leave; the loader clears it at the mod's disable.
pub struct BiomeTints {
    table: Option<AmmlRenderTable>,
    module: &'static str,
}

impl BiomeTints {
    pub(crate) fn new(table: Option<AmmlRenderTable>, module: &'static str) -> Self {
        Self { table, module }
    }

    /// Sets this mod's tint; `None` clears it, and does nothing when this mod holds none. The same tint again does
    /// nothing. Game thread only (`Refused` elsewhere, `NotReady` before the first frame). `Refused` while another mod
    /// holds the tint; `Loader(INVALID_ARGUMENT)` for an empty name or a name over 128 bytes; `NotAvailable` without the
    /// area.
    pub fn set(&self, tint: Option<BiomeTintSpec<'_>>) -> Result<(), ApiError> {
        let set = self.table.and_then(|table| table.set_biome_tint).ok_or(ApiError::NotAvailable)?;
        let raw = tint.map(|tint| AmmlBiomeTint {
            size: AmmlBiomeTint::SIZE_V1,
            color: tint.color,
            line_color: tint.line_color,
            lines: match tint.lines {
                TintLines::Flat => AmmlBiomeTint::LINES_FLAT,
                TintLines::Grid => AmmlBiomeTint::LINES_GRID,
            },
            biome: AmmlStr::from_str(tint.biome),
        });
        let pointer = raw.as_ref().map_or(std::ptr::null(), std::ptr::from_ref);
        // SAFETY: the module id, the tint and its name live for the call; a null tint clears.
        #[allow(unsafe_code)]
        let status = unsafe { set(AmmlStr::from_str(self.module), pointer) };
        ApiError::check(status)
    }
}
