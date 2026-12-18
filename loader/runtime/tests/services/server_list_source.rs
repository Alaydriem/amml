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

const BASE: &str = "http://127.0.0.1:1";

#[test]
fn main_menu_is_off_by_default() {
    let mut source = ServerListSource::new();
    assert!(!source.main_menu());
    assert_eq!(source.set(1, BASE), Ok(()));
    assert!(!source.main_menu());
}

#[test]
fn the_holder_turns_the_main_menu_on_and_off() {
    let mut source = ServerListSource::new();
    assert_eq!(source.set(1, BASE), Ok(()));
    assert_eq!(source.set_main_menu(1, true), Ok(()));
    assert!(source.main_menu());
    assert_eq!(source.set_main_menu(1, false), Ok(()));
    assert!(!source.main_menu());
}

#[test]
fn another_mod_is_refused_and_the_wish_stays() {
    let mut source = ServerListSource::new();
    assert_eq!(source.set(1, BASE), Ok(()));
    assert_eq!(source.set_main_menu(1, true), Ok(()));
    assert_eq!(source.set_main_menu(2, false), Err(SourceRefusal::HeldByOther));
    assert!(source.main_menu());
}

#[test]
fn without_a_source_the_wish_is_refused() {
    let mut source = ServerListSource::new();
    assert_eq!(source.set_main_menu(1, true), Err(SourceRefusal::NotHeld));
    assert!(!source.main_menu());
}

#[test]
fn the_wish_stays_when_the_base_changes() {
    let mut source = ServerListSource::new();
    assert_eq!(source.set(1, BASE), Ok(()));
    assert_eq!(source.set_main_menu(1, true), Ok(()));
    assert_eq!(source.set(1, "http://127.0.0.1:2"), Ok(()));
    assert!(source.main_menu());
}

#[test]
fn withdrawing_or_clearing_the_source_ends_the_wish() {
    let mut source = ServerListSource::new();
    assert_eq!(source.set(1, BASE), Ok(()));
    assert_eq!(source.set_main_menu(1, true), Ok(()));
    assert_eq!(source.set(1, ""), Ok(()));
    assert!(!source.main_menu());
    assert_eq!(source.set(1, BASE), Ok(()));
    assert!(!source.main_menu(), "a new source starts with the wish off");
    assert_eq!(source.set_main_menu(1, true), Ok(()));
    assert!(source.clear(1));
    assert!(!source.main_menu());
}
