use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HubHello {
    pub server: String,
    pub protocol: u32,
}

impl HubHello {
    pub const SERVER: &'static str = "amml-hub";
    pub const PROTOCOL: u32 = 2;

    pub fn new() -> Self {
        Self { server: Self::SERVER.to_string(), protocol: Self::PROTOCOL }
    }

    pub fn is_ours(&self) -> bool {
        self.server == Self::SERVER && self.protocol == Self::PROTOCOL
    }
}

impl Default for HubHello {
    fn default() -> Self {
        Self::new()
    }
}
