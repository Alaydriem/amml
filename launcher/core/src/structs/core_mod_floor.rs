use crate::ModId;

// The least version of a core mod that works with the AMML in an instance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoreModFloor {
    pub id: ModId,
    pub version: String,
}
