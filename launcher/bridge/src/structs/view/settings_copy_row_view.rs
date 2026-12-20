use serde::Serialize;
use ts_rs::TS;

// One mod whose settings a copy replaces. `name` is the listing title, else the id; `parts` is `config`, `data` or both.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SettingsCopyRowView {
    pub id: String,
    pub name: String,
    pub parts: Vec<String>,
    #[ts(type = "number")]
    pub bytes: u64,
}
