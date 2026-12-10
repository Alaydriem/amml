use crate::{BlockedMod, ResolvedMod};

// The mods a new instance gets: the core mods of the official registry and every `default` mod.
#[derive(Debug, Clone, Default)]
pub struct DefaultMods {
    pub mods: Vec<ResolvedMod>,
    // default mods of a registry that could not be read: id and reason
    pub skipped: Vec<(String, String)>,
    // default mods whose releases all need a newer AMML than the level asked for
    pub blocked: Vec<BlockedMod>,
    // mods offered unticked; a new instance gets one only when the player picks it
    pub optional: Vec<ResolvedMod>,
}
