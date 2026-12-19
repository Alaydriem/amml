use super::WorldPackView;
use serde::Serialize;
use ts_rs::TS;

// One world of a data folder. Times are Unix milliseconds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct WorldView {
    pub id: String,
    pub name: String,
    pub folder: String,
    pub mode: Option<String>,
    #[ts(type = "number")]
    pub bytes: u64,
    #[ts(type = "number | null")]
    pub last_played: Option<u64>,
    pub packs: Vec<WorldPackView>,
    pub readable: bool,
}
