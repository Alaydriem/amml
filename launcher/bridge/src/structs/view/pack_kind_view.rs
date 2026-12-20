use serde::Serialize;
use ts_rs::TS;

// What a pack changes: the look (resource) or the behaviour (behavior).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum PackKindView {
    Resource,
    Behavior,
}
