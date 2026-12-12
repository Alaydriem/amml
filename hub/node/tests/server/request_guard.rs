//! `RequestGuard`: pages from other sites and foreign host names are refused; programs with no `Origin` pass.

use amml_hub::RequestGuard;

const PORT: u16 = 28250;

#[test]
fn browser_origin_is_403() {
    for origin in [
        "https://evil.example",
        "http://evil.example",
        "http://127.0.0.1.evil.example",
        "http://localhost.evil.example:28250",
        "https://127.0.0.1:28250",
        "http://127.0.0.1:28250/path",
        "http://127.0.0.1:abc",
        "http://127.0.0.1:",
        "null",
        "",
    ] {
        assert!(!RequestGuard::allows(Some(origin), Some("127.0.0.1:28250"), PORT), "{origin:?} must be refused");
    }
}

#[test]
fn loopback_origin_is_allowed() {
    for origin in [
        "http://127.0.0.1",
        "http://127.0.0.1:28250",
        "http://127.0.0.1:3000",
        "http://localhost",
        "http://localhost:5173",
        "http://LocalHost:5173",
        "http://[::1]",
        "http://[::1]:8080",
    ] {
        assert!(RequestGuard::allows(Some(origin), Some("127.0.0.1:28250"), PORT), "{origin:?} must pass");
    }
}

#[test]
fn foreign_host_is_403() {
    for host in [
        None,
        Some("evil.example"),
        Some("evil.example:28250"),
        Some("127.0.0.1"),
        Some("127.0.0.1:28251"),
        Some("localhost:1"),
        Some("[::1]:28250"),
        Some("127.0.0.1:28250.evil.example"),
        Some("192.168.1.5:28250"),
    ] {
        assert!(!RequestGuard::allows(None, host, PORT), "{host:?} must be refused");
    }
    assert!(RequestGuard::allows(None, Some("127.0.0.1:28250"), PORT));
    assert!(RequestGuard::allows(None, Some("localhost:28250"), PORT));
}

#[test]
fn no_origin_is_allowed() {
    assert!(RequestGuard::allows(None, Some("127.0.0.1:28250"), PORT));
}
