use crate::PlacedItem;
use amml_gdk::TreeOps;
use std::path::{Path, PathBuf};

// An AMML that is in an instance while the files it replaced are still aside: `commit` deletes them, `undo` puts them
// back.
#[must_use]
#[derive(Debug)]
pub struct AmmlPlacement {
    version: String,
    pub(crate) placed: Vec<PlacedItem>,
    // folders the placement made, parents first
    pub(crate) created: Vec<PathBuf>,
}

impl AmmlPlacement {
    pub(crate) fn new(version: String) -> AmmlPlacement {
        AmmlPlacement { version, placed: Vec::new(), created: Vec::new() }
    }

    pub fn version(&self) -> &str {
        &self.version
    }

    pub fn commit(self) {
        for item in &self.placed {
            if let Some(old) = &item.replaced {
                Self::delete(old);
            }
        }
    }

    // removes what was placed, puts what it replaced back, and removes the folders it made when they are empty
    pub fn undo(self) {
        for item in self.placed.iter().rev() {
            Self::delete(&item.target);
            if let Some(old) = &item.replaced
                && let Err(error) = std::fs::rename(old, &item.target)
            {
                curia::error!("a replaced file was not restored", {
                    file: item.target.display().to_string(),
                    error: error.to_string(),
                });
            }
        }
        for dir in self.created.iter().rev() {
            let _ = std::fs::remove_dir(dir);
        }
    }

    fn delete(path: &Path) {
        if !path.exists() {
            return;
        }
        let outcome = if path.is_dir() {
            TreeOps::remove(path).map_err(|error| error.to_string())
        } else {
            std::fs::remove_file(path).map_err(|error| error.to_string())
        };
        if let Err(error) = outcome {
            curia::warn!("a file was not deleted", { file: path.display().to_string(), error: error });
        }
    }
}
