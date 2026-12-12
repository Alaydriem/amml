use std::sync::Arc;

use axum::extract::{Request, State};
use axum::http::{StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

// Keeps web pages out of the hub. A request with an `Origin` header that is not a loopback page is refused, and so is
// a request whose `Host` is not this machine's loopback name and the hub port (this stops DNS rebinding). A request
// with no `Origin` header comes from a program, not a page, and passes.
#[derive(Debug)]
pub struct RequestGuard {
    port: u16,
}

impl RequestGuard {
    pub fn new(port: u16) -> Self {
        Self { port }
    }

    pub fn new_shared(port: u16) -> Arc<Self> {
        Arc::new(Self::new(port))
    }

    // true when a request with these header values may pass: `origin` is absent or a loopback page, and `host` is
    // `127.0.0.1:<port>` or `localhost:<port>`
    pub fn allows(origin: Option<&str>, host: Option<&str>, port: u16) -> bool {
        origin.is_none_or(Self::origin_is_loopback) && host.is_some_and(|host| Self::host_is_hub(host, port))
    }

    // axum middleware: `403` when `allows` says no
    pub async fn check(State(guard): State<Arc<Self>>, request: Request, next: Next) -> Response {
        let headers = request.headers();
        let origin = headers.get(header::ORIGIN).map(|value| value.to_str().unwrap_or(""));
        let host = headers.get(header::HOST).and_then(|value| value.to_str().ok());
        if Self::allows(origin, host, guard.port) {
            next.run(request).await
        } else {
            StatusCode::FORBIDDEN.into_response()
        }
    }

    fn host_is_hub(host: &str, port: u16) -> bool {
        let host = host.to_ascii_lowercase();
        let Some(rest) = host.strip_prefix("127.0.0.1:").or_else(|| host.strip_prefix("localhost:")) else {
            return false;
        };
        rest == port.to_string()
    }

    // `http://127.0.0.1`, `http://localhost` and `http://[::1]`, each with an optional port and nothing after it
    fn origin_is_loopback(origin: &str) -> bool {
        let origin = origin.to_ascii_lowercase();
        let Some(authority) = origin.strip_prefix("http://") else {
            return false;
        };
        let after_name = if let Some(rest) = authority.strip_prefix("[::1]") {
            rest
        } else if let Some(rest) = authority.strip_prefix("127.0.0.1") {
            rest
        } else if let Some(rest) = authority.strip_prefix("localhost") {
            rest
        } else {
            return false;
        };
        match after_name.strip_prefix(':') {
            None => after_name.is_empty(),
            Some(port) => !port.is_empty() && port.len() <= 5 && port.bytes().all(|byte| byte.is_ascii_digit()),
        }
    }
}
