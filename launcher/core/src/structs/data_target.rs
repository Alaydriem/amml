use std::path::PathBuf;

// A data folder that instances use as the game's roaming folder, with the instances that use it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataTarget {
    // `shared` for the shared data folder, else `own:` and the first instance name in name order, so an instance
    // named `shared` can never be taken for the shared folder
    pub id: String,
    pub folder: PathBuf,
    pub shared: bool,
    // in name order
    pub instances: Vec<String>,
}

impl DataTarget {
    pub const SHARED_ID: &'static str = "shared";
    pub const OWN_PREFIX: &'static str = "own:";
    const BEDROCK: &'static str = "Minecraft Bedrock";

    pub fn own_id(name: &str) -> String {
        format!("{}{name}", Self::OWN_PREFIX)
    }

    pub fn bedrock(&self) -> PathBuf {
        self.folder.join(Self::BEDROCK)
    }
}
