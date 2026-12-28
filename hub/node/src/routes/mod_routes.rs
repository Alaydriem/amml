use std::sync::Arc;

use amml_hub_protocol::{
    BodyEncoding, CallBody, CallReply, CallRequest, Limits, NodeCatalog, RouteMethod, RoutePath, RouteReply,
    RouteRequest, RouteSpec,
};
use axum::body::Body;
use axum::extract::{Request, State};
use axum::http::{HeaderMap, HeaderName, HeaderValue, Method, StatusCode, header};
use axum::response::{IntoResponse, Response};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;

use super::{DocsPage, OpenApiDoc, ProblemReply};
use crate::gate::HubGate;
use crate::members::Forwarder;
use crate::node::InstanceId;
use crate::server::{GateGuard, InstancePick};

// The REST side of the hub: `/mods/<mod>/<path>` goes to the route that an instance registered, `/openapi.json`
// describes the routes and `/docs` shows them.
pub struct ModRoutes {
    forwarder: Arc<Forwarder>,
    gate: Arc<HubGate>,
}

impl ModRoutes {
    pub const PREFIX: &'static str = "/mods";
    pub const OPENAPI: &'static str = "/openapi.json";
    pub const DOCS: &'static str = "/docs";
    pub const INSTANCE_HEADER: &'static str = "AMML-Instance";

    pub fn new(forwarder: Arc<Forwarder>, gate: Arc<HubGate>) -> Self {
        Self { forwarder, gate }
    }

    pub fn new_shared(forwarder: Arc<Forwarder>, gate: Arc<HubGate>) -> Arc<Self> {
        Arc::new(Self::new(forwarder, gate))
    }

    // the routes as one router; the server that serves them layers its request guard over it. The mod routes need the
    // bearer; the two pages are open while agent access is on
    pub fn router(forwarder: Arc<Forwarder>, gate: Arc<HubGate>) -> axum::Router {
        let mods = axum::Router::new()
            .route("/mods/{*path}", axum::routing::any(Self::mod_route))
            .route_layer(axum::middleware::from_fn_with_state(Arc::clone(&gate), GateGuard::check));
        axum::Router::new()
            .merge(mods)
            .route(Self::OPENAPI, axum::routing::get(Self::openapi))
            .route(Self::DOCS, axum::routing::get(Self::docs))
            .with_state(Self::new_shared(forwarder, gate))
    }

    async fn openapi(State(routes): State<Arc<Self>>) -> Response {
        if !GateGuard::docs_open(&routes.gate).await {
            return GateGuard::off();
        }
        let catalogs: Vec<(InstanceId, NodeCatalog)> =
            routes.forwarder.registry().list().into_iter().map(|member| (member.id, member.catalog)).collect();
        axum::Json(OpenApiDoc::build(&catalogs)).into_response()
    }

    async fn docs(State(routes): State<Arc<Self>>) -> Response {
        if !GateGuard::docs_open(&routes.gate).await {
            return GateGuard::off();
        }
        axum::response::Html(DocsPage::html()).into_response()
    }

    async fn mod_route(State(routes): State<Arc<Self>>, request: Request) -> Response {
        let (parts, body) = request.into_parts();
        let Some(method) = Self::method(&parts.method) else {
            return ProblemReply::with_status(StatusCode::NOT_FOUND, "the hub has no route for this HTTP method");
        };
        let Some((module, path)) = parts.uri.path().strip_prefix("/mods/").and_then(|rest| rest.split_once('/')) else {
            return ProblemReply::with_status(StatusCode::NOT_FOUND, "a route is /mods/<mod>/<path>");
        };
        let path = format!("/{path}");
        if let Err(error) = RoutePath::check(&path) {
            return ProblemReply::with_status(StatusCode::BAD_REQUEST, error.to_string());
        }
        let instance = match parts.headers.get(Self::INSTANCE_HEADER).map(|value| value.to_str()) {
            None => None,
            Some(Ok(name)) => Some(name),
            Some(Err(_)) => {
                return ProblemReply::with_status(
                    StatusCode::BAD_REQUEST,
                    "the AMML-Instance header is not plain text",
                );
            }
        };
        let offers = Self::offers(&routes.forwarder, module, method, &path);
        let candidates: Vec<InstanceId> = offers.iter().map(|(id, _)| id.clone()).collect();
        let missing = || {
            ProblemReply::with_status(
                StatusCode::NOT_FOUND,
                format!("no instance offers {} /mods/{module}{path}", Self::method_name(method)),
            )
        };
        if instance == Some(InstancePick::ALL) {
            return ProblemReply::with_status(StatusCode::BAD_REQUEST, "\"*\" is only for tools; name one instance");
        }
        if candidates.is_empty() || instance.is_some_and(|name| !candidates.iter().any(|id| id.as_str() == name)) {
            return missing();
        }
        let target = match InstancePick::resolve(instance, &candidates, false) {
            Ok(picked) => picked.into_iter().next(),
            Err(failure) => return ProblemReply::from_failure(&failure),
        };
        let Some(target) = target else { return missing() };
        let Some((_, spec)) = offers.into_iter().find(|(id, _)| *id == target) else { return missing() };
        let bytes = match axum::body::to_bytes(body, Limits::MAX_BODY_BYTES).await {
            Ok(bytes) => bytes,
            Err(_) => {
                return ProblemReply::from_failure(&amml_hub_protocol::CallFailure::TooLarge);
            }
        };
        let (body, body_encoding) = match String::from_utf8(bytes.to_vec()) {
            Ok(text) => (text, BodyEncoding::Utf8),
            Err(raw) => (STANDARD.encode(raw.into_bytes()), BodyEncoding::Base64),
        };
        let call = CallRequest {
            module: module.to_owned(),
            name: spec.path.clone(),
            body: CallBody::Route(RouteRequest {
                method,
                path,
                query: parts.uri.query().unwrap_or("").to_owned(),
                headers: Self::forwarded_headers(&parts.headers),
                body,
                body_encoding,
            }),
            deadline_ms: Forwarder::now_ms().saturating_add(spec.timeout_ms.min(Limits::HARD_MAX_TIMEOUT_MS)),
        };
        let reply = routes.forwarder.send(&target, call).await;
        Self::with_instance(Self::response(reply), &target)
    }

    // each instance that offers `method path` of `module`, with the route it matched
    fn offers(forwarder: &Forwarder, module: &str, method: RouteMethod, path: &str) -> Vec<(InstanceId, RouteSpec)> {
        let mut found = Vec::new();
        for member in forwarder.registry().list() {
            let spec = member
                .catalog
                .mods
                .iter()
                .filter(|candidate| candidate.module == module)
                .flat_map(|candidate| candidate.routes.iter())
                .find(|route| route.method == method && Self::matches(&route.path, path));
            if let Some(spec) = spec {
                found.push((member.id, spec.clone()));
            }
        }
        found
    }

    // `template` is a registered path; a `{name}` segment takes any one segment of `path`
    fn matches(template: &str, path: &str) -> bool {
        let mut template = template.split('/');
        let mut path = path.split('/');
        loop {
            match (template.next(), path.next()) {
                (None, None) => return true,
                (Some(want), Some(have)) => {
                    let is_param = want.len() > 2 && want.starts_with('{') && want.ends_with('}');
                    if !(want == have || (is_param && !have.is_empty())) {
                        return false;
                    }
                }
                _ => return false,
            }
        }
    }

    fn method(method: &Method) -> Option<RouteMethod> {
        match *method {
            Method::GET => Some(RouteMethod::Get),
            Method::POST => Some(RouteMethod::Post),
            Method::PUT => Some(RouteMethod::Put),
            Method::PATCH => Some(RouteMethod::Patch),
            Method::DELETE => Some(RouteMethod::Delete),
            _ => None,
        }
    }

    fn method_name(method: RouteMethod) -> &'static str {
        match method {
            RouteMethod::Get => "GET",
            RouteMethod::Post => "POST",
            RouteMethod::Put => "PUT",
            RouteMethod::Patch => "PATCH",
            RouteMethod::Delete => "DELETE",
        }
    }

    // the request headers that mean something to the mod: not the ones of the connection, not the pairing bearer, not the instance choice
    fn forwarded_headers(headers: &HeaderMap) -> Vec<(String, String)> {
        const SKIPPED: [&str; 9] = [
            "host",
            "connection",
            "content-length",
            "transfer-encoding",
            "keep-alive",
            "upgrade",
            "te",
            "trailer",
            "authorization",
        ];
        headers
            .iter()
            .filter(|(name, _)| {
                !SKIPPED.contains(&name.as_str()) && !name.as_str().eq_ignore_ascii_case(Self::INSTANCE_HEADER)
            })
            .filter_map(|(name, value)| value.to_str().ok().map(|text| (name.as_str().to_owned(), text.to_owned())))
            .collect()
    }

    fn response(reply: CallReply) -> Response {
        match reply {
            CallReply::Route(route) => Self::route_response(route),
            CallReply::Failed(failure) => ProblemReply::from_failure(&failure),
            CallReply::Tool(_) => ProblemReply::with_status(
                StatusCode::INTERNAL_SERVER_ERROR,
                "the mod answered a route with a tool reply",
            ),
            CallReply::Done => ProblemReply::with_status(
                StatusCode::INTERNAL_SERVER_ERROR,
                "the mod answered a route with a control reply",
            ),
        }
    }

    // the reply of the mod as it is: its status, content type and body
    fn route_response(route: RouteReply) -> Response {
        let Ok(status) = StatusCode::from_u16(route.status) else {
            return ProblemReply::with_status(
                StatusCode::INTERNAL_SERVER_ERROR,
                "the mod sent a status that is not valid",
            );
        };
        let bytes = match route.body_encoding {
            BodyEncoding::Utf8 => route.body.into_bytes(),
            BodyEncoding::Base64 => match STANDARD.decode(route.body.as_bytes()) {
                Ok(bytes) => bytes,
                Err(_) => {
                    return ProblemReply::with_status(
                        StatusCode::INTERNAL_SERVER_ERROR,
                        "the mod sent a body that is not base64",
                    );
                }
            },
        };
        let mut response = Response::new(Body::from(bytes));
        *response.status_mut() = status;
        if let Ok(value) = HeaderValue::from_str(&route.content_type)
            && !route.content_type.is_empty()
        {
            response.headers_mut().insert(header::CONTENT_TYPE, value);
        }
        response
    }

    fn with_instance(mut response: Response, id: &InstanceId) -> Response {
        if let Ok(value) = HeaderValue::from_str(id.as_str()) {
            response.headers_mut().insert(HeaderName::from_static("amml-instance"), value);
        }
        response
    }
}
