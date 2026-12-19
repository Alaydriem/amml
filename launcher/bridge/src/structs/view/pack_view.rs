use super::{PackKindView, PackPlaceView};
use serde::Serialize;
use ts_rs::TS;

// One pack folder of a data folder. `name`, `version` and `kind` are null when its manifest cannot be read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PackView {
    pub folder: String,
    pub folder_name: String,
    pub name: Option<String>,
    pub version: Option<String>,
    pub kind: Option<PackKindView>,
    pub place: PackPlaceView,
    // the world a pack inside a world belongs to
    pub world: Option<String>,
    pub used_by: u32,
}
