use serde::Serialize;
use ts_rs::TS;

// What the save dialog of an export starts with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ExportDefaultView {
    // the world or pack name made safe for Windows, with `.mcworld` or `.mcpack`
    pub file_name: String,
    // the player's Downloads folder
    pub folder: String,
    // `mcworld` or `mcpack`
    pub extension: String,
    // the world or pack name, for the notice after the export
    pub name: String,
    // the size of the folder, which decides between the notice and the progress page
    #[ts(type = "number")]
    pub bytes: u64,
}
