use serde::Serialize;

// The answer of a launch: the instance, its hub id and whether the game showed its window.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchReply {
    pub name: String,
    pub hub_id: String,
    pub window_open: bool,
}

impl LaunchReply {
    pub fn new(name: &str, hub_id: String, window_open: bool) -> LaunchReply {
        LaunchReply { name: name.to_owned(), hub_id, window_open }
    }
}
