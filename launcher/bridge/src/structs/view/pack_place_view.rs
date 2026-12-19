use serde::Serialize;
use ts_rs::TS;

// Where a pack lives: the global packs, the development packs, or inside a world.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum PackPlaceView {
    Global,
    Development,
    World,
}
