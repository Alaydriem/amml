use amml_hub_protocol::{CallTimeout, Limits, ToolSpec};
use serde_json::json;

fn spec(default_ms: u64, max_ms: u64, field: Option<&str>) -> ToolSpec {
    ToolSpec {
        name: "press".to_string(),
        description: String::new(),
        input_schema: json!({}),
        default_timeout_ms: default_ms,
        max_timeout_ms: max_ms,
        timeout_field: field.map(str::to_string),
    }
}

#[test]
fn timeout_field_is_clamped_to_max() {
    let spec = spec(5_000, 60_000, Some("timeout_ms"));
    let deadline = CallTimeout::resolve(&spec, &json!({"timeout_ms": 900000}), 1_000);
    assert_eq!(deadline, 1_000 + 60_000);
}

#[test]
fn timeout_field_below_max_is_used() {
    let spec = spec(5_000, 60_000, Some("timeout_ms"));
    let deadline = CallTimeout::resolve(&spec, &json!({"timeout_ms": 7000}), 1_000);
    assert_eq!(deadline, 1_000 + 7_000);
}

#[test]
fn missing_timeout_field_uses_default() {
    let spec = spec(5_000, 60_000, Some("timeout_ms"));
    assert_eq!(CallTimeout::resolve(&spec, &json!({}), 1_000), 6_000);
    let no_field = self::spec(5_000, 60_000, None);
    assert_eq!(CallTimeout::resolve(&no_field, &json!({"timeout_ms": 9000}), 1_000), 6_000);
    assert_eq!(CallTimeout::resolve(&spec, &json!({"timeout_ms": "soon"}), 1_000), 6_000);
}

#[test]
fn max_above_hard_limit_is_clamped_to_900000() {
    let spec = spec(5_000, 5_000_000, Some("timeout_ms"));
    let deadline = CallTimeout::resolve(&spec, &json!({"timeout_ms": 4_000_000}), 0);
    assert_eq!(deadline, Limits::HARD_MAX_TIMEOUT_MS);
    assert_eq!(deadline, 900_000);
}

#[test]
fn default_above_max_is_clamped_to_max() {
    let spec = spec(120_000, 60_000, None);
    assert_eq!(CallTimeout::resolve(&spec, &json!({}), 0), 60_000);
}

#[test]
fn deadline_does_not_overflow() {
    let spec = spec(5_000, 60_000, None);
    assert_eq!(CallTimeout::resolve(&spec, &json!({}), u64::MAX), u64::MAX);
}
