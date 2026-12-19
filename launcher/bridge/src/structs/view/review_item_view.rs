use super::{PackKindView, ReviewStatusView};
use serde::Serialize;
use ts_rs::TS;

// One pack or world found in an import file. `worlds` names the worlds on the old version of a replaced pack.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ReviewItemView {
    pub world: bool,
    pub name: String,
    pub version: Option<String>,
    pub pack_kind: Option<PackKindView>,
    pub status: ReviewStatusView,
    pub old_version: Option<String>,
    pub worlds: Vec<String>,
    #[ts(type = "number")]
    pub bytes: u64,
    pub mode: Option<String>,
    pub name_taken: bool,
}
