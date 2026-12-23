use crate::{CoreModFloor, ModId};
use amml_registry::ReleaseVersion;
use std::io::Read;
use std::path::Path;

// Reads `amml/core-mods.txt` of an instance: one `<mod id> <least version>` per line.
pub struct CoreModFloors;

impl CoreModFloors {
    const LINE_LIMIT: usize = 16;
    const BYTE_LIMIT: u64 = 4096;

    pub fn read(instance: &Path) -> Vec<CoreModFloor> {
        let path = instance.join("amml").join("core-mods.txt");
        let mut text = String::new();
        let read = std::fs::File::open(&path).and_then(|file| file.take(Self::BYTE_LIMIT).read_to_string(&mut text));
        if let Err(error) = read {
            if error.kind() != std::io::ErrorKind::NotFound {
                curia::warn!("the core mod floors were not read", {
                    file: path.display().to_string(),
                    error: error.to_string(),
                });
            }
            return Vec::new();
        }
        text.lines().take(Self::LINE_LIMIT).filter_map(Self::line).collect()
    }

    fn line(line: &str) -> Option<CoreModFloor> {
        let mut words = line.split_whitespace();
        let first = words.next()?;
        let floor = match (ModId::parse(first), words.next(), words.next()) {
            (Ok(id), Some(version), None) if ReleaseVersion::parse(version).is_ok() => {
                Some(CoreModFloor { id, version: version.to_string() })
            }
            _ => None,
        };
        if floor.is_none() {
            curia::warn!("a bad core mod floor line was skipped", { line: line.to_string() });
        }
        floor
    }
}
