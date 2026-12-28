use std::sync::Arc;

use axum::extract::State;
use axum::extract::ws::WebSocketUpgrade;
use axum::extract::ws::rejection::WebSocketUpgradeRejection;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use tokio::sync::Semaphore;
use tokio_util::sync::CancellationToken;

use super::{ControlsSession, ControlsTiming};
use crate::gate::{GateVerdict, HubGate};
use crate::members::{ControlBounds, Forwarder};
use crate::routes::ProblemReply;

// The controls socket: `GET /controls` with the bearer of the controls gate. `403` for any request with an `Origin`
// header: its clients are programs, not pages. `503` while controls access is off, or
// with no controls gate, or while `MAX_CLIENTS` sockets are open (one more is refused, none is closed to make room);
// `403` for a missing or wrong bearer. The server that mounts it puts its request guard around it.
pub struct ControlsRoute {
    forwarder: Arc<Forwarder>,
    gate: Option<Arc<HubGate>>,
    timing: ControlsTiming,
    stop: CancellationToken,
    clients: Arc<Semaphore>,
}

impl ControlsRoute {
    pub const PATH: &'static str = "/controls";
    pub const MAX_CLIENTS: usize = 8;
    // a press is far smaller; a frame past this closes the socket
    pub const MAX_FRAME_BYTES: usize = 64 * 1024;

    // the most a socket holds unsent: room for the largest catalog, and no more for a client that does not read
    pub const MAX_WRITE_BYTES: usize = 2 * ControlBounds::MAX_CATALOG_BYTES;

    // the open sockets close when `stop` is cancelled
    pub fn new(
        forwarder: Arc<Forwarder>,
        gate: Option<Arc<HubGate>>,
        timing: ControlsTiming,
        stop: CancellationToken,
    ) -> Self {
        let clients = Arc::new(Semaphore::new(Self::MAX_CLIENTS));
        Self { forwarder, gate, timing, stop, clients }
    }

    pub fn new_shared(
        forwarder: Arc<Forwarder>,
        gate: Option<Arc<HubGate>>,
        timing: ControlsTiming,
        stop: CancellationToken,
    ) -> Arc<Self> {
        Arc::new(Self::new(forwarder, gate, timing, stop))
    }

    pub fn router(route: Arc<Self>) -> axum::Router {
        axum::Router::new().route(Self::PATH, axum::routing::get(Self::open)).with_state(route)
    }

    // returns when no socket is open
    pub async fn closed(&self) {
        let _ = self.clients.acquire_many(Self::MAX_CLIENTS as u32).await;
    }

    async fn open(
        State(route): State<Arc<Self>>,
        headers: HeaderMap,
        upgrade: Result<WebSocketUpgrade, WebSocketUpgradeRejection>,
    ) -> Response {
        if headers.contains_key(header::ORIGIN) {
            return StatusCode::FORBIDDEN.into_response();
        }
        let Some(gate) = route.gate.clone() else {
            return Self::off();
        };
        let authorization = headers.get(header::AUTHORIZATION).and_then(|value| value.to_str().ok()).map(str::to_owned);
        match ControlsSession::verdict(&gate, authorization.clone()).await {
            GateVerdict::Pass => {}
            GateVerdict::Off => return Self::off(),
            GateVerdict::NotPaired => {
                return ProblemReply::titled(
                    StatusCode::FORBIDDEN,
                    "Not paired",
                    "Pair this device again from the AMML Launcher.",
                );
            }
        }
        let upgrade = match upgrade {
            Ok(upgrade) => upgrade,
            Err(rejection) => return rejection.into_response(),
        };
        let Ok(place) = Arc::clone(&route.clients).try_acquire_owned() else {
            return ProblemReply::titled(
                StatusCode::SERVICE_UNAVAILABLE,
                "Too many clients",
                "Close another controls client.",
            );
        };
        let session =
            ControlsSession::new(Arc::clone(&route.forwarder), gate, authorization, route.timing, route.stop.clone());
        upgrade
            .max_message_size(Self::MAX_FRAME_BYTES)
            .max_frame_size(Self::MAX_FRAME_BYTES)
            .max_write_buffer_size(Self::MAX_WRITE_BYTES)
            .on_upgrade(move |socket| async move {
                session.run(socket).await;
                drop(place);
            })
    }

    fn off() -> Response {
        ProblemReply::titled(
            StatusCode::SERVICE_UNAVAILABLE,
            "Controls access is off",
            "Turn on controls access in the AMML Launcher.",
        )
    }
}
