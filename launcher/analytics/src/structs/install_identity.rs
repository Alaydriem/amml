use crate::AnalyticsState;

// The anonymous id of this install, the day it began, and whether this run is its first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallIdentity {
    pub id: String,
    pub install_date: String,
    pub first_run: bool,
}

impl InstallIdentity {
    // A stored id is kept. With no id, a launcher that already had a settings file is an upgrade, not a new install.
    pub fn resolve(state: &AnalyticsState, settings_existed: bool, today: &str) -> InstallIdentity {
        let install_date = state.install_date.clone().unwrap_or_else(|| today.to_string());
        match &state.install_id {
            Some(id) => InstallIdentity { id: id.clone(), install_date, first_run: false },
            None => {
                InstallIdentity { id: uuid::Uuid::new_v4().to_string(), install_date, first_run: !settings_existed }
            }
        }
    }
}
