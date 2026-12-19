use super::{PackKindView, PackPlaceView};
use serde::Serialize;
use ts_rs::TS;

// A pack a world lists. `place` is null when no pack with that UUID is found (missing).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct WorldPackView {
    pub uuid: String,
    pub name: Option<String>,
    pub version: String,
    pub kind: PackKindView,
    pub place: Option<PackPlaceView>,
}
