use super::ReviewItemView;
use serde::Serialize;
use ts_rs::TS;

// One import file: what it holds, or why it is refused.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FileReviewView {
    pub file: String,
    pub name: String,
    pub items: Vec<ReviewItemView>,
    pub refused: Option<String>,
}
