use amml_hub_protocol::{NameError, ToolName};

#[test]
fn full_name_joins_with_underscore() {
    assert_eq!(ToolName::full("headless", "press"), Ok("headless_press".to_string()));
}

#[test]
fn name_of_64_is_accepted_and_65_is_refused() {
    let tool_64 = "a".repeat(64 - "m_".len());
    assert_eq!(ToolName::full("m", &tool_64).map(|n| n.len()), Ok(64));
    let tool_65 = "a".repeat(65 - "m_".len());
    assert_eq!(ToolName::full("m", &tool_65), Err(NameError::TooLong(65, 64)));
}

#[test]
fn name_over_64_is_refused() {
    let tool = "a".repeat(80);
    let refused = ToolName::full("headless", &tool);
    assert_eq!(refused, Err(NameError::TooLong(89, 64)));
    assert_eq!(refused.map_err(|error| error.to_string()), Err("name is 89 characters, the limit is 64".to_owned()));
}

#[test]
fn name_with_dot_or_space_is_refused() {
    assert_eq!(ToolName::full("head.less", "press"), Err(NameError::BadChar('.')));
    assert_eq!(ToolName::full("headless", "press key"), Err(NameError::BadChar(' ')));
}

#[test]
fn empty_module_or_tool_is_refused() {
    assert_eq!(ToolName::full("", "press"), Err(NameError::Empty));
    assert_eq!(ToolName::full("headless", ""), Err(NameError::Empty));
}

#[test]
fn dash_and_digits_are_accepted() {
    assert_eq!(ToolName::full("a-1", "B_2"), Ok("a-1_B_2".to_string()));
}
