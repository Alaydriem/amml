use serde_json::Value;

use crate::rules::Limits;
use crate::structs::ToolSpec;

pub struct CallTimeout;

impl CallTimeout {
    pub fn resolve(spec: &ToolSpec, args: &Value, now_ms: u64) -> u64 {
        let max = spec.max_timeout_ms.min(Limits::HARD_MAX_TIMEOUT_MS);
        let requested = spec.timeout_field.as_deref().and_then(|field| args.get(field)).and_then(Value::as_u64);
        let wait = requested.unwrap_or(spec.default_timeout_ms).min(max);
        now_ms.saturating_add(wait)
    }
}
