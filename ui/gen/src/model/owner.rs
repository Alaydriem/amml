use serde::Deserialize;

/// The crate that a token is generated into, by crate name.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize)]
#[serde(transparent)]
pub struct Owner(String);

impl Owner {
    /// The kit crate. Every other owner depends on it.
    pub const KIT: &'static str = "amml-ui";
    /// The studio component crate.
    pub const STUDIO: &'static str = "amml-studio-ui";

    pub fn new(name: impl Into<String>) -> Self {
        Self(name.into())
    }

    pub fn kit() -> Self {
        Self::new(Self::KIT)
    }

    pub fn studio() -> Self {
        Self::new(Self::STUDIO)
    }

    pub fn name(&self) -> &str {
        &self.0
    }

    pub fn is_kit(&self) -> bool {
        self.0 == Self::KIT
    }
}
