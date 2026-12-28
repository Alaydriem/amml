use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClientMessage {
    Press {
        press: u64,
        // None is any running instance.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        instance: Option<String>,
        mod_id: String,
        control: String,
        step: i8,
    },
}
