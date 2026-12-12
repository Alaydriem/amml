#[derive(Debug, thiserror::Error)]
pub enum AnalyticsError {
    #[error("file error: {0}")]
    Io(#[from] std::io::Error),
    #[error("send failed: {0}")]
    Post(String),
}
