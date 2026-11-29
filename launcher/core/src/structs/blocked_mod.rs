use crate::{NeedsAmml, RegistryRef};
use amml_registry::ModDocument;

// A default mod that no release fits the AMML level: which registry listed it and the AMML it needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockedMod {
    pub registry: RegistryRef,
    pub document: ModDocument,
    pub needs: NeedsAmml,
}
