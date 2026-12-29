use std::sync::Arc;
use std::time::Duration;

use amml_hub_protocol::{HubHello, Limits, MemberRef, RegisterRequest, ReplyPost, StatePost};
use axum::Json;
use axum::extract::{DefaultBodyLimit, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use tokio_util::sync::CancellationToken;

use super::{ControlBounds, Forwarder, MemberInfo, MemberRegistry};
use crate::errors::RegistryError;
use crate::node::InstanceId;

// The hub's member endpoint. `GET /member/hello` names the hub; the other routes register a member, hand it its next
// call, take its reply and its control states, and note its heartbeat. A poll blocks up to `POLL_WAIT` for the next call: `200` with the
// call, `204` with none, `404` for a member the hub does not know, `503` while the hub stops. The routes are open:
// the hub listens on `127.0.0.1` only, and the guard of the server that mounts them decides who may reach them.
pub struct MemberRoute {
    forwarder: Arc<Forwarder>,
    cancel: CancellationToken,
}

impl MemberRoute {
    pub const HELLO: &'static str = "/member/hello";
    pub const REGISTER: &'static str = "/member/register";
    pub const POLL: &'static str = "/member/poll";
    pub const REPLY: &'static str = "/member/reply";
    pub const HEARTBEAT: &'static str = "/member/heartbeat";
    pub const UNREGISTER: &'static str = "/member/unregister";
    pub const STATE: &'static str = "/member/state";
    pub const POLL_WAIT: Duration = Duration::from_secs(25);
    // what a reply post may hold beyond a reply of `Limits::MAX_BODY_BYTES`: the member id, the call number and the
    // framing of the post
    pub const REPLY_ENVELOPE_BYTES: usize = 64 * 1024;

    // what a registration may hold: tools and routes, and the largest control list within the `ControlBounds`. JSON
    // can write one character or one byte of an icon as six
    pub const REGISTER_BYTES: usize = 2 * 1024 * 1024
        + 6 * (ControlBounds::MAX_ICON_BYTES
            + ControlBounds::MAX_CONTROLS * 3 * ControlBounds::MAX_LAUNCHER_CHARS
            + ControlBounds::MAX_GROUPS * (ControlBounds::MAX_MOD_ID_CHARS + ControlBounds::MAX_NAME_CHARS))
        + ControlBounds::MAX_CONTROLS * 256;

    pub fn new(forwarder: Arc<Forwarder>, cancel: CancellationToken) -> Self {
        Self { forwarder, cancel }
    }

    pub fn new_shared(forwarder: Arc<Forwarder>, cancel: CancellationToken) -> Arc<Self> {
        Arc::new(Self::new(forwarder, cancel))
    }

    // all seven member routes as one router; a server that adds more routes merges this router into its own and puts
    // its request guard around the whole
    pub fn router(route: Arc<Self>) -> axum::Router {
        axum::Router::new()
            .route(Self::HELLO, axum::routing::get(Self::hello))
            .route(
                Self::REGISTER,
                axum::routing::post(Self::register).layer(DefaultBodyLimit::max(Self::REGISTER_BYTES)),
            )
            .route(Self::POLL, axum::routing::get(Self::poll))
            .route(
                Self::REPLY,
                axum::routing::post(Self::reply)
                    .layer(DefaultBodyLimit::max(Limits::MAX_BODY_BYTES + Self::REPLY_ENVELOPE_BYTES)),
            )
            .route(Self::HEARTBEAT, axum::routing::post(Self::heartbeat))
            .route(Self::UNREGISTER, axum::routing::post(Self::unregister))
            .route(Self::STATE, axum::routing::post(Self::state))
            .with_state(route)
    }

    async fn hello() -> Json<HubHello> {
        Json(HubHello::new())
    }

    async fn register(State(route): State<Arc<Self>>, Json(request): Json<RegisterRequest>) -> Response {
        let info = MemberInfo::new(InstanceId::new(request.id), request.pid, false, request.catalog);
        match route.registry().register(info) {
            Ok(()) => Json(HubHello::new()).into_response(),
            Err(RegistryError::Taken(_)) => StatusCode::CONFLICT.into_response(),
            Err(RegistryError::Full(_)) => StatusCode::SERVICE_UNAVAILABLE.into_response(),
        }
    }

    async fn poll(State(route): State<Arc<Self>>, Query(member): Query<MemberRef>) -> Response {
        let id = InstanceId::new(member.id);
        let registry = Arc::clone(route.registry());
        let next = tokio::select! {
            _ = route.cancel.cancelled() => return StatusCode::SERVICE_UNAVAILABLE.into_response(),
            next = registry.next(&id, Self::POLL_WAIT) => next,
        };
        match next {
            Ok(Some(forwarded)) => Json(forwarded).into_response(),
            Ok(None) => StatusCode::NO_CONTENT.into_response(),
            Err(_) => StatusCode::NOT_FOUND.into_response(),
        }
    }

    async fn reply(State(route): State<Arc<Self>>, Json(post): Json<ReplyPost>) -> StatusCode {
        let member = InstanceId::new(post.id);
        route.registry().touch(&member);
        route.forwarder.complete(post.call, &member, post.reply);
        StatusCode::NO_CONTENT
    }

    async fn heartbeat(State(route): State<Arc<Self>>, Json(member): Json<MemberRef>) -> StatusCode {
        if route.registry().touch(&InstanceId::new(member.id)) { StatusCode::NO_CONTENT } else { StatusCode::NOT_FOUND }
    }

    async fn unregister(State(route): State<Arc<Self>>, Json(member): Json<MemberRef>) -> StatusCode {
        route.registry().unregister(&InstanceId::new(member.id));
        StatusCode::NO_CONTENT
    }

    async fn state(State(route): State<Arc<Self>>, Json(post): Json<StatePost>) -> StatusCode {
        let taken = route.registry().set_states(&InstanceId::new(post.id), post.states);
        if taken { StatusCode::NO_CONTENT } else { StatusCode::NOT_FOUND }
    }

    fn registry(&self) -> &Arc<MemberRegistry> {
        self.forwarder.registry()
    }
}
