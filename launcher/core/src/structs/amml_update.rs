// What an AMML update of an instance did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AmmlUpdate {
    Installed(String),
    // the installed release is newer than the listed one, so nothing changed
    KeptNewer { installed: String, listed: String },
}
