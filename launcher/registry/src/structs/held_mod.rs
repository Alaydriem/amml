use serde::{Deserialize, Serialize};

use super::{Listing, ModRelease};

/// One mod release that waits for its AMML release to become public.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeldMod {
    pub namespace: String,
    pub name: String,
    // the AMML version it was built against, after replacement
    pub amml: String,
    pub release: ModRelease,
    pub listing: Listing,
}

impl HeldMod {
    pub fn id(&self) -> String {
        format!("@{}/{}", self.namespace, self.name)
    }
}
