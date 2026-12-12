use std::io;
use std::net::TcpListener;
use std::sync::Arc;

use tokio_util::sync::CancellationToken;

use super::ServeHandle;
use crate::members::{Forwarder, MemberServer};

// The function that serves the hub port once a node holds it. The node gives it the bound listener, the forwarder of
// the hub and a token that is cancelled when the node stops (so open polls can end); it returns the handle that
// stops the server. The supervisor knows no server type: the one that serves MCP and the guard is passed in here.
#[derive(Clone)]
pub struct ServeFn {
    start: Arc<dyn Fn(TcpListener, Arc<Forwarder>, CancellationToken) -> io::Result<ServeHandle> + Send + Sync>,
}

impl ServeFn {
    pub fn new(
        start: impl Fn(TcpListener, Arc<Forwarder>, CancellationToken) -> io::Result<ServeHandle> + Send + Sync + 'static,
    ) -> Self {
        Self { start: Arc::new(start) }
    }

    // serves the member routes and nothing else
    pub fn members_only() -> Self {
        Self::new(MemberServer::start)
    }

    // must run inside a tokio runtime
    pub fn start(
        &self,
        listener: TcpListener,
        forwarder: Arc<Forwarder>,
        cancel: CancellationToken,
    ) -> io::Result<ServeHandle> {
        (self.start)(listener, forwarder, cancel)
    }
}
