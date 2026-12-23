use amml_launcher_core::{LauncherError, LauncherSettings, RegistryRef};

#[test]
fn a_plain_http_or_unparsable_registry_is_refused() {
    assert!(matches!(RegistryRef::parse("http://x/"), Err(LauncherError::BadSettings(_))));
    assert!(matches!(RegistryRef::parse("not a url"), Err(LauncherError::BadSettings(_))));
    assert!(matches!(RegistryRef::parse("https://"), Err(LauncherError::BadSettings(_))));
    assert_eq!(RegistryRef::parse("https://x.org/reg").unwrap().base, "https://x.org/reg/");
}

#[test]
fn cache_keys_differ_per_registry_and_are_path_safe() {
    let first = RegistryRef::parse("https://x.org/reg/").unwrap().cache_key();
    let second = RegistryRef::parse("https://y.org/reg/").unwrap().cache_key();
    assert_ne!(first, second);
    for key in [first, second] {
        assert_eq!(key.len(), 16);
        assert!(key.chars().all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c)));
    }
}

#[test]
fn an_early_ref_keeps_its_identity_and_reads_below_preview() {
    let official = LauncherSettings::official();
    let early = official.early();

    assert_eq!(early.base, official.base);
    assert!(early.is_official());
    assert_eq!(early.cache_key(), official.cache_key());
    assert_eq!(official.url("registry.json"), format!("{}registry.json", official.base));
    assert_eq!(early.url("registry.json"), format!("{}preview/registry.json", official.base));
    assert_eq!(official.store_key(), official.cache_key());
    assert_ne!(early.store_key(), official.store_key());

    let stand_in = RegistryRef::official_at("https://x.org/reg/".to_string()).early();
    assert!(stand_in.is_official());
    assert_eq!(stand_in.url("icons/a.png"), "https://x.org/reg/preview/icons/a.png");
}
