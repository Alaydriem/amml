use std::sync::Arc;

use axum::extract::{Request, State};
use axum::http::{StatusCode, header};
use axum::middleware::Next;
use axum::response::Response;

use crate::gate::{GateVerdict, HubGate};
use crate::routes::ProblemReply;

// Keeps agents out of the hub until the user has switched agent access on and the request carries the pairing bearer.
// The keyring read is blocking, so every call into the gate runs off the async workers.
pub struct GateGuard;

impl GateGuard {
    // axum middleware: `503` while agent access is off, `403` for a missing or wrong bearer
    pub async fn check(State(gate): State<Arc<HubGate>>, request: Request, next: Next) -> Response {
        let authorization =
            request.headers().get(header::AUTHORIZATION).and_then(|value| value.to_str().ok()).map(str::to_owned);
        let verdict = tokio::task::spawn_blocking(move || gate.verdict(authorization.as_deref()))
            .await
            .unwrap_or(GateVerdict::Off);
        match verdict {
            GateVerdict::Pass => next.run(request).await,
            GateVerdict::Off => Self::off(),
            GateVerdict::NotPaired => ProblemReply::titled(
                StatusCode::FORBIDDEN,
                "Not paired",
                "Pair this agent again from the AMML Launcher.",
            ),
        }
    }

    // true when the pages that run nothing may be shown
    pub async fn docs_open(gate: &Arc<HubGate>) -> bool {
        let gate = Arc::clone(gate);
        tokio::task::spawn_blocking(move || gate.docs_open()).await.unwrap_or(false)
    }

    // the answer while agent access is off
    pub fn off() -> Response {
        ProblemReply::titled(
            StatusCode::SERVICE_UNAVAILABLE,
            "Agent access is off",
            "Turn on agent access in the AMML Launcher.",
        )
    }
}
