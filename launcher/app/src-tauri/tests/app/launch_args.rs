use amml_launcher_app_lib::app::{LaunchArgs, LaunchRequest};

fn parse(args: &[&str]) -> Option<LaunchRequest> {
    let args: Vec<String> =
        std::iter::once("amml-launcher-app.exe").chain(args.iter().copied()).map(String::from).collect();
    LaunchArgs::parse(&args)
}

#[test]
fn launch_args_read_a_name_with_spaces() {
    assert_eq!(parse(&["--launch", "My Play World"]), Some(LaunchRequest::Named("My Play World".to_string())));
}

#[test]
fn launch_default_is_read() {
    assert_eq!(parse(&["--launch-default"]), Some(LaunchRequest::Default));
}

#[test]
fn a_launch_flag_without_a_name_is_ignored() {
    assert_eq!(parse(&["--launch"]), None);
    assert_eq!(parse(&["--launch", ""]), None);
    assert_eq!(parse(&["--launch", "--other"]), None);
    assert_eq!(parse(&["C:\\packs\\a.mcpack"]), None);
}
