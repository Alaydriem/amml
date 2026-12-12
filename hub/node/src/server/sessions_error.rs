use rmcp::transport::streamable_http_server::session::local::LocalSessionManagerError;

// Why a session call failed: the hub is full of sessions, or the session store refused.
#[derive(Debug, thiserror::Error)]
pub enum SessionsError {
    #[error("the hub holds the most sessions it allows")]
    Full,
    #[error(transparent)]
    Local(#[from] LocalSessionManagerError),
}
