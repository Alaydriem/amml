/// Where an AMML version is, with the version that stands for it after replacement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AmmlState {
    Public(String),
    Held(String),
}
