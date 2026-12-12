use amml_launcher_bridge::InstanceView;
use serde::Serialize;
use std::path::Path;

// One instance as the hub tools and routes list it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstanceEntry {
    pub name: String,
    pub hub_id: String,
    pub game: String,
    pub amml_installed: bool,
    pub mod_count: u32,
    pub running: bool,
}

impl InstanceEntry {
    pub fn new(view: &InstanceView) -> InstanceEntry {
        InstanceEntry {
            name: view.name.clone(),
            hub_id: Self::hub_id(view),
            game: view.game.clone(),
            amml_installed: view.amml_installed,
            mod_count: view.mod_count,
            running: view.running_since.is_some(),
        }
    }

    // the file name of the instance folder, the id a running game gives the hub
    pub fn hub_id(view: &InstanceView) -> String {
        Path::new(&view.folder)
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| view.name.clone())
    }
}
