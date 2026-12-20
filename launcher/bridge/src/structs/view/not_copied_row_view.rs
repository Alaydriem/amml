use crate::NotCopiedReasonView;
use serde::Serialize;
use ts_rs::TS;

// One source mod whose settings are not copied. `detail` is the install error of a mod that failed to install.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct NotCopiedRowView {
    pub id: String,
    pub name: String,
    pub reason: NotCopiedReasonView,
    pub detail: Option<String>,
}
