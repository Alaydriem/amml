#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum NameError {
    #[error("name is empty")]
    Empty,
    #[error("name is {0} characters, the limit is {1}")]
    TooLong(usize, usize),
    #[error("character {0:?} is not allowed, use a-z, A-Z, 0-9, _ and -")]
    BadChar(char),
    #[error("route path must start with /")]
    PathNoSlash,
    #[error("route path must not contain a .. segment")]
    PathDotDot,
}
