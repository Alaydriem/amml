// Why the settings of one source mod were not copied.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotCopiedReason {
    // a new instance gets only core, default and optional mods
    NotInNewInstanceList,
    NotInTarget,
    FailedToInstall(String),
}

impl NotCopiedReason {
    // `target` is the name of the instance the settings were meant for
    pub fn text(&self, target: &str) -> String {
        match self {
            Self::NotInNewInstanceList => "not in the new-instance list. Install it, then copy settings.".to_string(),
            Self::NotInTarget => format!("not installed in {target}. Install it, then copy again."),
            Self::FailedToInstall(reason) => format!("it was not installed: {reason}"),
        }
    }
}
