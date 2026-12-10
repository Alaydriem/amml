use super::NeedsAmmlView;
use serde::Serialize;
use ts_rs::TS;

// One mod a new instance gets, or would get if its default release fitted the AMML level. `icon_url` is the registry
// base plus the listing's relative icon path.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct NewInstanceModView {
    pub id: String,
    pub title: String,
    pub summary: String,
    pub version: String,
    #[ts(type = "number")]
    pub size: u64,
    pub icon_url: Option<String>,
    pub core: bool,
    // offered unticked: the player picks it or not
    pub optional: bool,
    pub needs_amml: Option<NeedsAmmlView>,
}
