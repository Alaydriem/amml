use crate::IsoTime;
use std::collections::BTreeMap;

// One usage event: a name, the time it happened and its own properties.
#[derive(Debug, Clone, PartialEq)]
pub struct UsageEvent {
    pub name: String,
    pub timestamp: String,
    pub properties: BTreeMap<String, serde_json::Value>,
}

impl UsageEvent {
    pub fn new(name: &str) -> UsageEvent {
        UsageEvent { name: name.to_string(), timestamp: IsoTime::now(), properties: BTreeMap::new() }
    }

    pub fn with(mut self, key: &str, value: impl Into<serde_json::Value>) -> UsageEvent {
        self.properties.insert(key.to_string(), value.into());
        self
    }
}
