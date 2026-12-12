//! Problem details of failed calls.

use amml_hub::ProblemReply;
use amml_hub_protocol::CallFailure;
use axum::http::StatusCode;

#[test]
fn each_failure_has_its_status_and_busy_says_when_to_retry() {
    let cases = [
        (CallFailure::NotFound, StatusCode::NOT_FOUND),
        (CallFailure::Closed, StatusCode::SERVICE_UNAVAILABLE),
        (CallFailure::Busy, StatusCode::SERVICE_UNAVAILABLE),
        (CallFailure::Timeout, StatusCode::GATEWAY_TIMEOUT),
        (CallFailure::Panicked, StatusCode::INTERNAL_SERVER_ERROR),
        (CallFailure::TooLarge, StatusCode::PAYLOAD_TOO_LARGE),
        (CallFailure::Bad("why".to_owned()), StatusCode::BAD_REQUEST),
    ];
    for (failure, status) in cases {
        let reply = ProblemReply::from_failure(&failure);
        assert_eq!(reply.status(), status, "{failure:?}");
        assert_eq!(reply.headers()["content-type"], "application/problem+json");
        let retry = reply.headers().get("retry-after").map(|value| value.to_str().unwrap().to_owned());
        assert_eq!(retry, (failure == CallFailure::Busy).then(|| "1".to_owned()), "{failure:?}");
    }
}
