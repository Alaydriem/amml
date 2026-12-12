use crate::{AnalyticsError, AnalyticsState};
use std::path::PathBuf;

// The analytics state file.
pub struct AnalyticsStore {
    path: PathBuf,
}

impl AnalyticsStore {
    pub fn new(path: PathBuf) -> AnalyticsStore {
        AnalyticsStore { path }
    }

    // Never fails: a missing, unreadable or malformed file gives the defaults.
    pub fn load(&self) -> AnalyticsState {
        let text = match std::fs::read_to_string(&self.path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return AnalyticsState::defaults(),
            Err(error) => {
                curia::warn!("the analytics file was not read", { error: error.to_string() });
                return AnalyticsState::defaults();
            }
        };
        match Self::parse(&text) {
            Some(state) => state,
            None => {
                curia::warn!("the analytics file is malformed, so the defaults are used");
                AnalyticsState::defaults()
            }
        }
    }

    pub fn save(&self, state: &AnalyticsState) -> Result<(), AnalyticsError> {
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut text = format!("enabled = {}\n", state.enabled);
        let keys = [
            ("install_id", &state.install_id),
            ("install_date", &state.install_date),
            ("last_version", &state.last_version),
        ];
        for (key, value) in keys {
            if let Some(value) = value {
                text.push_str(&format!("{key} = {}\n", Self::quote(value)));
            }
        }
        let mut temporary = self.path.clone().into_os_string();
        temporary.push(".tmp");
        let temporary = PathBuf::from(temporary);
        std::fs::write(&temporary, text)?;
        std::fs::rename(&temporary, &self.path)?;
        Ok(())
    }

    fn parse(text: &str) -> Option<AnalyticsState> {
        let hcl::Value::Object(map) = hcl::from_str::<hcl::Value>(text).ok()? else {
            return None;
        };
        let mut state = AnalyticsState::defaults();
        if let Some(value) = map.get("enabled") {
            let hcl::Value::Bool(flag) = value else {
                return None;
            };
            state.enabled = *flag;
        }
        state.install_id = Self::text_key(&map, "install_id")?;
        state.install_date = Self::text_key(&map, "install_date")?;
        state.last_version = Self::text_key(&map, "last_version")?;
        Some(state)
    }

    // Outer None: the key has the wrong type. Inner None: the key is absent.
    fn text_key(map: &hcl::Map<String, hcl::Value>, key: &str) -> Option<Option<String>> {
        match map.get(key) {
            None => Some(None),
            Some(hcl::Value::String(text)) => Some(Some(text.clone())),
            Some(_) => None,
        }
    }

    fn quote(text: &str) -> String {
        let mut quoted = String::with_capacity(text.len() + 2);
        quoted.push('"');
        let mut chars = text.chars().peekable();
        while let Some(character) = chars.next() {
            match character {
                '\\' => quoted.push_str("\\\\"),
                '"' => quoted.push_str("\\\""),
                '\n' => quoted.push_str("\\n"),
                '\r' => quoted.push_str("\\r"),
                '\t' => quoted.push_str("\\t"),
                '$' if chars.peek() == Some(&'{') => quoted.push_str("$$"),
                '%' if chars.peek() == Some(&'{') => quoted.push_str("%%"),
                other => quoted.push(other),
            }
        }
        quoted.push('"');
        quoted
    }
}
