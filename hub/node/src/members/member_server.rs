use std::io;
use std::net::TcpListener;
use std::sync::Arc;

use tokio_util::sync::CancellationToken;

use super::{Forwarder, MemberRoute};
use crate::node::ServeHandle;

// A server of the member routes alone: what a hub serves until a server with more routes is passed to the node.
pub struct MemberServer;

impl MemberServer {
    // serves `listener` until the handle stops; `cancel` ends the open polls. Must run inside a tokio runtime
    pub fn start(
        listener: TcpListener,
        forwarder: Arc<Forwarder>,
        cancel: CancellationToken,
    ) -> io::Result<ServeHandle> {
        let listener = tokio::net::TcpListener::from_std(listener)?;
        let router = MemberRoute::router(MemberRoute::new_shared(forwarder, cancel));
        let stop = CancellationToken::new();
        let stopped = stop.clone();
        let task = tokio::spawn(async move {
            let _ = axum::serve(listener, router).with_graceful_shutdown(stopped.cancelled_owned()).await;
        });
        Ok(ServeHandle::new(stop, task))
    }
}
