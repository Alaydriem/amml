/// Why the agent access entry could not be read or written. No variant carries secret text.
#[derive(Debug, thiserror::Error)]
pub enum AgentError {
    #[error("the keyring could not be opened")]
    Keyring,
    #[error("the agent access entry holds a value the launcher cannot read")]
    Unreadable,
    #[error("the system could not make a random secret")]
    Random,
}

impl serde::Serialize for AgentError {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_string())
    }
}
