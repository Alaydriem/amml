use amml_runtime::JoinSchemeBook;

#[test]
fn a_join_to_an_address_only_http_answered_goes_over_http() {
    let mut book = JoinSchemeBook::new();
    let https_ping = JoinSchemeBook::ping_of("https://tbs8.example.gg:19132/v1/join").unwrap();
    let http_ping = JoinSchemeBook::ping_of("http://tbs8.example.gg:19132/v1/join").unwrap();
    assert!(https_ping.secure);
    assert!(!http_ping.secure);
    book.record_answer(&http_ping);
    assert_eq!(
        book.join_url("https://tbs8.example.gg:19132/v1/join/2035305002"),
        Some("http://tbs8.example.gg:19132/v1/join/2035305002".to_string())
    );
}

#[test]
fn a_join_to_an_address_that_answered_https_is_left_alone() {
    let mut book = JoinSchemeBook::new();
    book.record_answer(&JoinSchemeBook::ping_of("http://play.example.net:19132/v1/join").unwrap());
    book.record_answer(&JoinSchemeBook::ping_of("https://play.example.net:19132/v1/join").unwrap());
    assert_eq!(book.join_url("https://play.example.net:19132/v1/join/1"), None);
}

#[test]
fn an_address_nobody_answered_or_another_port_is_left_alone() {
    let mut book = JoinSchemeBook::new();
    book.record_answer(&JoinSchemeBook::ping_of("http://a.example.gg:19132/v1/join").unwrap());
    assert_eq!(book.join_url("https://b.example.gg:19132/v1/join/1"), None);
    assert_eq!(book.join_url("https://a.example.gg:19133/v1/join/1"), None);
}

#[test]
fn addresses_compare_without_case() {
    let mut book = JoinSchemeBook::new();
    book.record_answer(&JoinSchemeBook::ping_of("http://TBS8.Example.gg:19132/v1/join").unwrap());
    assert_eq!(
        book.join_url("https://tbs8.example.gg:19132/v1/join/9"),
        Some("http://tbs8.example.gg:19132/v1/join/9".to_string())
    );
}

#[test]
fn a_join_after_a_routed_experience_call_goes_over_http_without_a_ping() {
    let mut book = JoinSchemeBook::new();
    book.note_experience_call(true);
    assert_eq!(
        book.join_url("https://tbs8.example.gg:19132/v1/join/3905396016675489613"),
        Some("http://tbs8.example.gg:19132/v1/join/3905396016675489613".to_string())
    );
}

#[test]
fn a_routed_experience_call_covers_only_the_next_join() {
    let mut book = JoinSchemeBook::new();
    book.note_experience_call(true);
    assert!(book.join_url("https://a.example.gg:19132/v1/join/1").is_some());
    assert_eq!(book.join_url("https://a.example.gg:19132/v1/join/1"), None);
}

#[test]
fn a_join_after_an_experience_call_microsoft_answered_is_left_alone() {
    let mut book = JoinSchemeBook::new();
    book.note_experience_call(true);
    book.note_experience_call(false);
    assert_eq!(book.join_url("https://geo.example.net:19132/v1/join/1"), None);
}

#[test]
fn a_routed_join_to_an_address_that_answered_https_is_left_alone() {
    let mut book = JoinSchemeBook::new();
    book.record_answer(&JoinSchemeBook::ping_of("https://play.example.net:19132/v1/join").unwrap());
    book.note_experience_call(true);
    assert_eq!(book.join_url("https://play.example.net:19132/v1/join/1"), None);
}

#[test]
fn only_status_pings_and_https_joins_count() {
    assert!(JoinSchemeBook::ping_of("https://a.example.gg:19132/v1/join?version=1.26.70&id=3").is_some());
    assert!(JoinSchemeBook::ping_of("https://a.example.gg:19132/v1/join/3").is_none());
    assert!(JoinSchemeBook::ping_of("https://a.example.gg:19132/api/v1/join").is_none());
    assert!(JoinSchemeBook::ping_of("ftp://a.example.gg/v1/join").is_none());
    let mut book = JoinSchemeBook::new();
    book.record_answer(&JoinSchemeBook::ping_of("http://a.example.gg:19132/v1/join").unwrap());
    assert_eq!(book.join_url("http://a.example.gg:19132/v1/join/1"), None);
    assert_eq!(book.join_url("https://a.example.gg:19132/v1/join"), None);
    assert_eq!(book.join_url("https://a.example.gg:19132/v1/other/1"), None);
}
