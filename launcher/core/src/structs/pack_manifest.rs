use crate::{LauncherError, PackKind};
use serde_json::Value;

// The parts of a pack's `manifest.json` the launcher uses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackManifest {
    pub uuid: String,
    pub version: [u32; 3],
    pub name: String,
    pub kind: PackKind,
}

impl PackManifest {
    // Lines that start with `//` are dropped first: many packs ship comments the JSON standard does not allow. The
    // version is an array `[1, 2, 3]` or a text `"1.2.3"`. A `resources` module makes a resource pack; a `data`,
    // `script` or `javascript` module a behavior pack.
    pub fn parse(bytes: &[u8]) -> Result<PackManifest, LauncherError> {
        let text = String::from_utf8_lossy(bytes);
        let text = text.trim_start_matches('\u{feff}');
        let kept: Vec<&str> = text.lines().filter(|line| !line.trim_start().starts_with("//")).collect();
        let value: Value = serde_json::from_str(&kept.join("\n")).map_err(|error| Self::bad(&error.to_string()))?;
        let header = value.get("header").ok_or_else(|| Self::bad("has no header"))?;
        let uuid = header.get("uuid").and_then(Value::as_str).ok_or_else(|| Self::bad("has no header uuid"))?;
        let version =
            header.get("version").and_then(Self::version).ok_or_else(|| Self::bad("has no header version"))?;
        let name = header.get("name").and_then(Value::as_str).unwrap_or(uuid).to_string();
        let kind = Self::kind(&value).ok_or_else(|| Self::bad("has no resources, data or script module"))?;
        Ok(PackManifest { uuid: uuid.to_lowercase(), version, name, kind })
    }

    pub fn version_text(version: [u32; 3]) -> String {
        format!("{}.{}.{}", version[0], version[1], version[2])
    }

    fn version(value: &Value) -> Option<[u32; 3]> {
        let parts: Vec<u32> = match value {
            Value::Array(items) => items.iter().map(|item| item.as_u64().map(|n| n as u32)).collect::<Option<_>>()?,
            Value::String(text) => {
                let core = text.split(['-', '+']).next().unwrap_or_default();
                core.split('.').map(|part| part.parse::<u32>().ok()).collect::<Option<_>>()?
            }
            _ => return None,
        };
        if parts.is_empty() || parts.len() > 3 {
            return None;
        }
        let mut version = [0u32; 3];
        version[..parts.len()].copy_from_slice(&parts);
        Some(version)
    }

    fn kind(value: &Value) -> Option<PackKind> {
        let modules = value.get("modules")?.as_array()?;
        let types: Vec<&str> = modules.iter().filter_map(|module| module.get("type").and_then(Value::as_str)).collect();
        if types.contains(&"resources") {
            return Some(PackKind::Resource);
        }
        if types.iter().any(|kind| matches!(*kind, "data" | "script" | "javascript")) {
            return Some(PackKind::Behavior);
        }
        None
    }

    fn bad(reason: &str) -> LauncherError {
        LauncherError::BadPackManifest(reason.to_string())
    }
}
