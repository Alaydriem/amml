use super::{AmmlRelease, HeldFile, HeldMod};

/// What one approval makes public, and what stays held.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Promotion {
    pub amml: AmmlRelease,
    pub mods: Vec<HeldMod>,
    // older held AMML versions that are never listed
    pub dropped: Vec<String>,
    pub held: HeldFile,
}
