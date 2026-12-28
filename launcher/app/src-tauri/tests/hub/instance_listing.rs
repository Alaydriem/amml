use amml_launcher_app_lib::hub::InstanceListing;

#[test]
fn a_failure_is_told_once_until_it_changes_or_ends() {
    let mut listing = InstanceListing::default();
    let bad = || Some("bad settings".to_string());

    assert!(listing.tells(bad()));
    assert!(!listing.tells(bad()));
    assert!(listing.tells(Some("no access".to_string())));
    assert!(!listing.tells(None));
    assert!(listing.tells(bad()));
}
