/// A server address the game pinged for its status, and whether the ping went over https.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PingTarget {
    /// `host:port` as the URL gave it, lowercase.
    pub address: String,
    pub secure: bool,
}
