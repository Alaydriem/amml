use amml_runtime::{ServerListSource, SourceRefusal};

#[test]
fn one_holder_at_a_time() {
    let mut source = ServerListSource::new();
    assert_eq!(source.set(1, "http://127.0.0.1:1"), Ok(()));
    assert_eq!(source.set(2, "http://127.0.0.1:2"), Err(SourceRefusal::HeldByOther));
    assert_eq!(source.base(), Some("http://127.0.0.1:1"));
    assert_eq!(source.set(1, "http://127.0.0.1:3"), Ok(()));
    assert_eq!(source.base(), Some("http://127.0.0.1:3"));
}

#[test]
fn empty_base_withdraws() {
    let mut source = ServerListSource::new();
    assert_eq!(source.set(1, "http://127.0.0.1:1"), Ok(()));
    assert_eq!(source.set(2, ""), Err(SourceRefusal::HeldByOther));
    assert_eq!(source.base(), Some("http://127.0.0.1:1"));
    assert_eq!(source.set(1, ""), Ok(()));
    assert_eq!(source.base(), None);
    assert_eq!(source.set(2, "http://127.0.0.1:2"), Ok(()));
}

#[test]
fn clear_ends_the_hold() {
    let mut source = ServerListSource::new();
    assert_eq!(source.set(1, "http://127.0.0.1:1"), Ok(()));
    assert!(!source.clear(2));
    assert!(source.clear(1));
    assert!(!source.clear(1));
    assert_eq!(source.base(), None);
}

#[test]
fn bad_base_is_refused() {
    let mut source = ServerListSource::new();
    assert_eq!(source.set(1, "http://example.net"), Err(SourceRefusal::BadBase));
    assert_eq!(source.base(), None);
    assert_eq!(source.set(1, "http://127.0.0.1:1"), Ok(()));
    assert_eq!(source.set(1, "ftp://x"), Err(SourceRefusal::BadBase));
    assert_eq!(source.base(), Some("http://127.0.0.1:1"));
}
