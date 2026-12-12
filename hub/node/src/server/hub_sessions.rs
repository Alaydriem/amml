use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use futures::Stream;
use rmcp::model::{ClientJsonRpcMessage, ServerJsonRpcMessage};
use rmcp::transport::streamable_http_server::session::local::{LocalSessionManager, SessionConfig};
use rmcp::transport::streamable_http_server::session::{ServerSseMessage, SessionId, SessionManager};

use super::SessionsError;

// The MCP sessions of the hub: a `LocalSessionManager` with a cap. At most `MAX_SESSIONS` sessions are open. A session
// that has been idle past its limit is closed first when a new one needs room; when all are in use the new session is
// refused. The idle limits are set here, not taken from the crate defaults.
#[derive(Debug)]
pub struct HubSessions {
    inner: LocalSessionManager,
    // the last use of each open session, and whether it has finished the `initialize` step
    seen: Mutex<HashMap<SessionId, (Instant, bool)>>,
}

impl HubSessions {
    pub const MAX_SESSIONS: usize = 64;
    // the worker of a session ends after this long without a message
    pub const KEEP_ALIVE: Duration = Duration::from_secs(300);
    // a session that never sends `initialize` ends after this long
    pub const INIT_TIMEOUT: Duration = Duration::from_secs(60);

    pub fn new() -> Self {
        let mut inner = LocalSessionManager::default();
        let mut config = SessionConfig::default();
        config.keep_alive = Some(Self::KEEP_ALIVE);
        config.init_timeout = Some(Self::INIT_TIMEOUT);
        inner.session_config = config;
        Self { inner, seen: Mutex::new(HashMap::new()) }
    }

    pub fn new_shared() -> std::sync::Arc<Self> {
        std::sync::Arc::new(Self::new())
    }

    // the number of sessions that count against `MAX_SESSIONS`
    pub fn open(&self) -> usize {
        self.lock().len()
    }

    fn touch(&self, id: &SessionId, ready: bool) {
        if let Some(entry) = self.lock().get_mut(id) {
            entry.0 = Instant::now();
            entry.1 |= ready;
        }
    }

    // takes the sessions that are idle past their limit out of the table; their workers end or are closed by the caller
    fn take_idle(seen: &mut HashMap<SessionId, (Instant, bool)>) -> Vec<SessionId> {
        let idle: Vec<SessionId> = seen
            .iter()
            .filter(|(_, (last, ready))| last.elapsed() > if *ready { Self::KEEP_ALIVE } else { Self::INIT_TIMEOUT })
            .map(|(id, _)| id.clone())
            .collect();
        for id in &idle {
            seen.remove(id);
        }
        idle
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<SessionId, (Instant, bool)>> {
        self.seen.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

impl Default for HubSessions {
    fn default() -> Self {
        Self::new()
    }
}

impl SessionManager for HubSessions {
    type Error = SessionsError;
    type Transport = <LocalSessionManager as SessionManager>::Transport;

    async fn create_session(&self) -> Result<(SessionId, Self::Transport), Self::Error> {
        let idle = {
            let mut seen = self.lock();
            if seen.len() < Self::MAX_SESSIONS {
                Vec::new()
            } else {
                let idle = Self::take_idle(&mut seen);
                if seen.len() >= Self::MAX_SESSIONS {
                    return Err(SessionsError::Full);
                }
                idle
            }
        };
        for id in &idle {
            self.inner.close_session(id).await?;
        }
        let (id, transport) = self.inner.create_session().await?;
        self.lock().insert(id.clone(), (Instant::now(), false));
        Ok((id, transport))
    }

    async fn initialize_session(
        &self,
        id: &SessionId,
        message: ClientJsonRpcMessage,
    ) -> Result<ServerJsonRpcMessage, Self::Error> {
        let reply = self.inner.initialize_session(id, message).await?;
        self.touch(id, true);
        Ok(reply)
    }

    async fn has_session(&self, id: &SessionId) -> Result<bool, Self::Error> {
        Ok(self.inner.has_session(id).await?)
    }

    async fn close_session(&self, id: &SessionId) -> Result<(), Self::Error> {
        self.lock().remove(id);
        Ok(self.inner.close_session(id).await?)
    }

    async fn create_stream(
        &self,
        id: &SessionId,
        message: ClientJsonRpcMessage,
    ) -> Result<impl Stream<Item = ServerSseMessage> + Send + Sync + 'static, Self::Error> {
        self.touch(id, false);
        Ok(self.inner.create_stream(id, message).await?)
    }

    async fn accept_message(&self, id: &SessionId, message: ClientJsonRpcMessage) -> Result<(), Self::Error> {
        self.touch(id, false);
        Ok(self.inner.accept_message(id, message).await?)
    }

    async fn create_standalone_stream(
        &self,
        id: &SessionId,
    ) -> Result<impl Stream<Item = ServerSseMessage> + Send + Sync + 'static, Self::Error> {
        self.touch(id, false);
        Ok(self.inner.create_standalone_stream(id).await?)
    }

    async fn resume(
        &self,
        id: &SessionId,
        last_event_id: String,
    ) -> Result<impl Stream<Item = ServerSseMessage> + Send + Sync + 'static, Self::Error> {
        self.touch(id, false);
        Ok(self.inner.resume(id, last_event_id).await?)
    }
}
