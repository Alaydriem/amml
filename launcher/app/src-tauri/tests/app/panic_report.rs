use amml_launcher_app_lib::app::PanicReport;

#[test]
fn windows_path_keeps_the_last_three_parts() {
    let path = "C:\\Users\\runneradmin\\.cargo\\registry\\src\\index\\ureq-3.5.0\\src\\lib.rs";
    let short = PanicReport::short_path(path);
    assert_eq!(short, "ureq-3.5.0/src/lib.rs");
    assert!(!short.contains(':'));
}

#[test]
fn unix_path_has_no_leading_slash() {
    let short = PanicReport::short_path("/home/build/.cargo/registry/src/ureq-3.5.0/src/lib.rs");
    assert_eq!(short, "ureq-3.5.0/src/lib.rs");
    assert!(!short.starts_with('/'));
}

#[test]
fn short_relative_path_stays() {
    assert_eq!(PanicReport::short_path("src/app/launcher_app.rs"), "src/app/launcher_app.rs");
    assert_eq!(PanicReport::short_path("main.rs"), "main.rs");
    assert_eq!(PanicReport::short_path("C:\\main.rs"), "main.rs");
}
