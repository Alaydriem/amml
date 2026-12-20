use crate::{NotCopiedRowView, SettingsCopyRowView};
use serde::Serialize;
use ts_rs::TS;

// What a settings copy from one instance into another would do, for the review step of the wizard.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SettingsCopyPreviewView {
    pub copied: Vec<SettingsCopyRowView>,
    pub not_copied: Vec<NotCopiedRowView>,
}
