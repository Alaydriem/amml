use serde::Serialize;
use ts_rs::TS;

// Why the settings of one source mod were not copied; the UI words it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum NotCopiedReasonView {
    NotInNewInstanceList,
    NotInTarget,
    FailedToInstall,
}
