use crate::{NeedsAmml, UpdateStatus};

// One line of an update check. The AMML row has the id `alaydriem/amml`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateRow {
    pub id: String,
    pub installed: Option<String>,
    pub available: Option<String>,
    pub status: UpdateStatus,
    // the newer AMML is for another API than the installed one, so mods need new releases
    pub api_change: bool,
    // set when the newest release needs a newer AMML than the instance has
    pub needs_amml: Option<NeedsAmml>,
    // the least version the instance's AMML works with, set when the installed one is older
    pub below_floor: Option<String>,
}
