use serde::Serialize;
use ts_rs::TS;

// What an import does with one item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ReviewStatusView {
    New,
    Replaces,
    AlreadyThere,
    AlreadyThereDevelopment,
    StaysInWorld,
    NewWorld,
}
