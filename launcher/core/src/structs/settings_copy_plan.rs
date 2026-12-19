use crate::{ModId, NotCopiedReason, SettingsCopyRow};

// What a settings copy will do. A source mod without a `config` or `data` folder is in neither list.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SettingsCopyPlan {
    pub copied: Vec<SettingsCopyRow>,
    pub not_copied: Vec<(ModId, NotCopiedReason)>,
}
