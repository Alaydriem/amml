use serde::Serialize;
use ts_rs::TS;

// A data folder an import can go to, with the instances that use it and those of them that run now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DataTargetView {
    // `shared`, or the first instance name of an own data folder
    pub id: String,
    pub folder: String,
    pub shared: bool,
    pub instances: Vec<String>,
    pub running: Vec<String>,
}
