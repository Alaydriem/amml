use std::sync::Arc;

use amml_runtime::BiomeTint;

use crate::ChunkAdapter;

// A chunk position and what `ChunkAdapter::column` gave for it.
type Column = ([i32; 2], Option<(usize, i32, i32)>);

/// What one chunk build paints with, on its thread, from the start of the build to its end: the tint and the line
/// texture as they were at the start, and the chunk of the last column of blocks. The chunk address lives only as
/// long as the section, which ends with the build.
#[derive(Clone)]
pub struct TintSection {
    tint: Arc<BiomeTint>,
    // The generation of the biome answers that belong to `tint`.
    generation: u32,
    solid_uv: Option<[f32; 2]>,
    column: Option<Column>,
}

impl TintSection {
    pub fn new(tint: Arc<BiomeTint>, generation: u32, solid_uv: Option<[f32; 2]>) -> Self {
        Self { tint, generation, solid_uv, column: None }
    }

    pub fn tint(&self) -> &BiomeTint {
        &self.tint
    }

    pub fn generation(&self) -> u32 {
        self.generation
    }

    /// The texture position of a line; `None` for no lines.
    pub fn solid_uv(&self) -> Option<[f32; 2]> {
        self.solid_uv
    }

    /// The biome at the block position `pos` of the block that is built: its chunk is searched for only when the last
    /// block was in another chunk column. 0 for none.
    ///
    /// # Safety
    /// `region` is the live block source of the running build, on its thread.
    pub(crate) unsafe fn biome(&mut self, chunks: &ChunkAdapter, region: usize, pos: [i32; 3]) -> usize {
        let at = [pos[0] >> 4, pos[2] >> 4];
        let column = match self.column {
            Some((held, column)) if held == at => column,
            _ => {
                // SAFETY: as the function's contract.
                let column = unsafe { chunks.column(region, at[0], at[1]) };
                self.column = Some((at, column));
                column
            }
        };
        // SAFETY: the column was given to this section, so its chunk is live for the build.
        column.map_or(0, |column| unsafe { chunks.biome_in(column, pos) })
    }

    /// As `biome`, for a block beside the one that is built: a chunk in another column is searched for and not kept,
    /// so the column of the built block stays.
    ///
    /// # Safety
    /// As `biome`.
    pub(crate) unsafe fn biome_beside(&self, chunks: &ChunkAdapter, region: usize, pos: [i32; 3]) -> usize {
        let at = [pos[0] >> 4, pos[2] >> 4];
        let column = match self.column {
            Some((held, column)) if held == at => column,
            // SAFETY: as the function's contract.
            _ => unsafe { chunks.column(region, at[0], at[1]) },
        };
        // SAFETY: the game gave the chunk of the column in this build.
        column.map_or(0, |column| unsafe { chunks.biome_in(column, pos) })
    }
}
