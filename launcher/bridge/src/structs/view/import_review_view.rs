use super::{DataTargetView, FileReviewView};
use serde::Serialize;
use ts_rs::TS;

// What an import into one target would write. `running` names an instance on the target whose game runs now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ImportReviewView {
    pub target: DataTargetView,
    pub files: Vec<FileReviewView>,
    pub packs: u32,
    pub worlds: u32,
    #[ts(type = "number")]
    pub bytes: u64,
    pub running: Option<String>,
}
