use std::io;
use std::net::{SocketAddr, TcpListener};
use std::sync::Arc;

use rmcp::transport::streamable_http_server::{StreamableHttpServerConfig, StreamableHttpService};
use tokio_util::sync::CancellationToken;

use super::{GateGuard, HubSessions, HubTools, RequestGuard, ToolWatch};
use crate::controls::{ControlsRoute, ControlsTiming};
use crate::gate::HubGate;
use crate::members::{Forwarder, MemberRoute};
use crate::node::{HubConfig, ServeFn, ServeHandle};
use crate::routes::ModRoutes;

// The HTTP server of the hub port: MCP at `/mcp`, the mod routes, the member routes and the `/controls` socket, all behind the `RequestGuard`; the agent paths are also behind the `GateGuard`, and `/controls` has its own gate.
pub struct HubServer {
    address: SocketAddr,
    handle: ServeHandle,
}

impl HubServer {
    pub const MCP_PATH: &'static str = "/mcp";

    // serves on `listener` (bound to `127.0.0.1`) until `stop`. Must run inside the tokio runtime that serves
    pub fn start(
        listener: TcpListener,
        forwarder: Arc<Forwarder>,
        config: HubConfig,
        gate: Arc<HubGate>,
    ) -> anyhow::Result<HubServer> {
        Ok(Self::launch(listener, forwarder, config, gate, None, CancellationToken::new())?)
    }

    // the function a `HubNode` serves with: a `HubServer` on the port the node holds. `HubNode::start_with` takes it
    // `/controls` answers `503` on a server from this function
    pub fn serve_fn(config: HubConfig, gate: Arc<HubGate>) -> ServeFn {
        Self::serving(config, gate, None)
    }

    // as `serve_fn`, with `/controls` open to the clients that `controls` lets in
    pub fn serve_fn_with_controls(config: HubConfig, gate: Arc<HubGate>, controls: Arc<HubGate>) -> ServeFn {
        Self::serving(config, gate, Some(controls))
    }

    fn serving(config: HubConfig, gate: Arc<HubGate>, controls: Option<Arc<HubGate>>) -> ServeFn {
        ServeFn::new(move |listener, forwarder, cancel| {
            Self::launch(listener, forwarder, config, Arc::clone(&gate), controls.clone(), cancel)
                .map(HubServer::into_handle)
        })
    }

    // the bound address
    pub fn local_addr(&self) -> SocketAddr {
        self.address
    }

    // ends the sessions and the server; the port is free when this returns
    pub async fn stop(self) {
        self.handle.stop().await;
    }

    // the handle that stops the server, for a caller that owns it elsewhere
    pub fn into_handle(self) -> ServeHandle {
        self.handle
    }

    // `cancel` also stops the server and ends the open polls of members
    fn launch(
        listener: TcpListener,
        forwarder: Arc<Forwarder>,
        config: HubConfig,
        gate: Arc<HubGate>,
        controls: Option<Arc<HubGate>>,
        cancel: CancellationToken,
    ) -> io::Result<HubServer> {
        listener.set_nonblocking(true)?;
        let address = listener.local_addr()?;
        if config.port != 0 && config.port != address.port() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "the listener is not bound to the configured port",
            ));
        }
        let listener = tokio::net::TcpListener::from_std(listener)?;
        let stop = cancel.child_token();
        let controls =
            ControlsRoute::new_shared(Arc::clone(&forwarder), controls, ControlsTiming::default(), stop.clone());
        let router = Self::assemble(address.port(), forwarder, gate, Arc::clone(&controls), &stop);
        let stopped = stop.clone();
        let task = tokio::spawn(async move {
            let served = axum::serve(listener, router).with_graceful_shutdown(stopped.cancelled_owned()).await;
            if let Err(error) = served {
                curia::error!("the hub server stopped", { error: error.to_string() });
            }
            // an upgraded socket outlives the server; the port is free only after it closed
            controls.closed().await;
        });
        Ok(HubServer { address, handle: ServeHandle::new(stop, task) })
    }

    // the router that `serve_fn` serves on `port`, with no controls gate, for a server that puts its own layer around
    // it. The listener must be bound to the loopback address: the member routes have no gate. Its open polls end when
    // `stop` is cancelled. Must run inside a tokio runtime
    pub fn router(port: u16, forwarder: Arc<Forwarder>, gate: Arc<HubGate>, stop: CancellationToken) -> axum::Router {
        let controls = ControlsRoute::new_shared(Arc::clone(&forwarder), None, ControlsTiming::default(), stop.clone());
        Self::assemble(port, forwarder, gate, controls, &stop)
    }

    fn assemble(
        port: u16,
        forwarder: Arc<Forwarder>,
        gate: Arc<HubGate>,
        controls: Arc<ControlsRoute>,
        stop: &CancellationToken,
    ) -> axum::Router {
        let watch = ToolWatch::start(Arc::clone(forwarder.registry()), stop.clone());
        let mod_routes = ModRoutes::router(Arc::clone(&forwarder), Arc::clone(&gate));
        let members = MemberRoute::new_shared(Arc::clone(&forwarder), stop.clone());
        let session_stop = stop.clone();
        let mcp_config = StreamableHttpServerConfig::default().with_cancellation_token(stop.child_token());
        let service: StreamableHttpService<HubTools, HubSessions> = StreamableHttpService::new(
            move || Ok(HubTools::new(Arc::clone(&forwarder), watch.subscribe(), session_stop.clone())),
            HubSessions::new_shared(),
            mcp_config,
        );
        let guard = RequestGuard::new_shared(port);
        axum::Router::new()
            .nest_service(Self::MCP_PATH, service)
            .layer(axum::middleware::from_fn_with_state(gate, GateGuard::check))
            .merge(MemberRoute::router(members))
            .merge(mod_routes)
            .merge(ControlsRoute::router(controls))
            .layer(axum::middleware::from_fn_with_state(guard, RequestGuard::check))
    }
}
