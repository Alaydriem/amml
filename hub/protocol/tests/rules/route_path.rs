use amml_hub_protocol::{NameError, RoutePath};

#[test]
fn route_path_must_start_with_slash_and_have_no_dotdot() {
    assert_eq!(RoutePath::check("/press"), Ok(()));
    assert_eq!(RoutePath::check("/a/b/c"), Ok(()));
    assert_eq!(RoutePath::check("press"), Err(NameError::PathNoSlash));
    assert_eq!(RoutePath::check(""), Err(NameError::PathNoSlash));
    assert_eq!(RoutePath::check("/a/../b"), Err(NameError::PathDotDot));
    assert_eq!(RoutePath::check("/.."), Err(NameError::PathDotDot));
}

#[test]
fn dots_inside_a_segment_are_allowed() {
    assert_eq!(RoutePath::check("/a..b"), Ok(()));
    assert_eq!(RoutePath::check("/file.png"), Ok(()));
}

#[test]
fn route_path_over_limit_is_refused() {
    let long = format!("/{}", "a".repeat(512));
    let refused = RoutePath::check(&long);
    assert_eq!(refused, Err(NameError::TooLong(513, 512)));
    assert_eq!(refused.map_err(|error| error.to_string()), Err("name is 513 characters, the limit is 512".to_owned()));
    let ok = format!("/{}", "a".repeat(511));
    assert_eq!(RoutePath::check(&ok), Ok(()));
}
