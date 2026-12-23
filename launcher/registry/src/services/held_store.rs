use std::path::{Path, PathBuf};

use crate::errors::RegistryError;
use crate::services::{JsonText, TreeStore};
use crate::structs::{HeldFile, HeldMod};

/// The record of held releases: `preview/held.json` and the icons of held mods beside it.
pub struct HeldStore {
    preview: PathBuf,
}

impl HeldStore {
    /// The folder of the registry tree that holds the preview.
    pub(crate) const FOLDER: &'static str = "preview";
    const HELD_FILE: &'static str = "held.json";
    const ICONS: &'static str = "held-icons";

    pub fn new(tree: &Path) -> Self {
        Self { preview: tree.join(Self::FOLDER) }
    }

    /// A tree without the file holds nothing.
    pub fn load(&self) -> Result<HeldFile, RegistryError> {
        let bad = |reason: String| RegistryError::BadTree(format!("{}: {reason}", Self::HELD_FILE));
        let Some(bytes) = TreeStore::read_if_present(&self.preview.join(Self::HELD_FILE))? else {
            return Ok(HeldFile::default());
        };
        let held: HeldFile = serde_json::from_slice(&bytes).map_err(|error| bad(error.to_string()))?;
        if held.schema != HeldFile::SCHEMA {
            return Err(bad(format!("schema {} is not {}", held.schema, HeldFile::SCHEMA)));
        }
        Ok(held)
    }

    pub fn save(&self, held: &HeldFile) -> Result<(), RegistryError> {
        TreeStore::write_if_changed(&self.preview.join(Self::HELD_FILE), &JsonText::pretty(held)?)
    }

    pub fn read_icon(&self, held: &HeldMod) -> Result<Option<Vec<u8>>, RegistryError> {
        TreeStore::read_if_present(&self.icon_path(held))
    }

    pub fn write_icon(&self, held: &HeldMod, bytes: &[u8]) -> Result<(), RegistryError> {
        TreeStore::write_if_changed(&self.icon_path(held), bytes)
    }

    pub fn remove_icon(&self, held: &HeldMod) -> Result<(), RegistryError> {
        TreeStore::remove_if_present(&self.icon_path(held))
    }

    fn icon_path(&self, held: &HeldMod) -> PathBuf {
        self.preview
            .join(Self::ICONS)
            .join(format!("@{}", held.namespace))
            .join(format!("{}-{}.png", held.name, held.release.version))
    }
}
