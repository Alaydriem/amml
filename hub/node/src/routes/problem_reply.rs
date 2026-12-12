use amml_hub_protocol::{CallFailure, Problem};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};

// An RFC 9457 error reply of the hub: `application/problem+json`.
pub struct ProblemReply;

impl ProblemReply {
    pub const CONTENT_TYPE: &'static str = "application/problem+json";

    // a reply with `status` and a plain-words `detail`; the title is the reason of the status
    pub fn with_status(status: StatusCode, detail: impl Into<String>) -> Response {
        Self::titled(status, status.canonical_reason().unwrap_or("Error"), &detail.into())
    }

    // a reply with `status`, its own `title` and a plain-words `detail`
    pub fn titled(status: StatusCode, title: &str, detail: &str) -> Response {
        let problem = Problem {
            type_uri: "about:blank".to_owned(),
            title: title.to_owned(),
            status: status.as_u16(),
            detail: detail.to_owned(),
        };
        let body = serde_json::to_vec(&problem).unwrap_or_default();
        let mut response = (status, body).into_response();
        response.headers_mut().insert(header::CONTENT_TYPE, HeaderValue::from_static(Self::CONTENT_TYPE));
        response
    }

    // the reply for a call that failed: not found 404, closed 503, busy 503 with `Retry-After: 1`, timeout 504,
    // panicked 500, too large 413, bad 400
    pub fn from_failure(failure: &CallFailure) -> Response {
        match failure {
            CallFailure::NotFound => Self::with_status(StatusCode::NOT_FOUND, "no such mod, route or instance"),
            CallFailure::Closed => Self::with_status(StatusCode::SERVICE_UNAVAILABLE, "the instance is gone"),
            CallFailure::Busy => {
                let mut response =
                    Self::with_status(StatusCode::SERVICE_UNAVAILABLE, "the instance is busy, try again");
                response.headers_mut().insert(header::RETRY_AFTER, HeaderValue::from_static("1"));
                response
            }
            CallFailure::Timeout => Self::with_status(StatusCode::GATEWAY_TIMEOUT, "the mod did not answer in time"),
            CallFailure::Panicked => {
                Self::with_status(StatusCode::INTERNAL_SERVER_ERROR, "the mod failed while it ran the call")
            }
            CallFailure::TooLarge => {
                Self::with_status(StatusCode::PAYLOAD_TOO_LARGE, "the request or the reply is too large")
            }
            CallFailure::Bad(reason) => Self::with_status(StatusCode::BAD_REQUEST, reason.clone()),
        }
    }
}
