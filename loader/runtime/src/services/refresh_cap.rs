use serde_json::Value;

use crate::CapOutcome;

/// Shortens how long the game keeps a Servers tab layout answer: the game holds each answer for the
/// `refreshPolicy.timeToLiveInSeconds` of its body, and every such value above `MAX_TTL_SECONDS` becomes
/// `MAX_TTL_SECONDS`.
pub struct RefreshCap;

impl RefreshCap {
    /// The longest time to live, in seconds, an answer keeps.
    pub const MAX_TTL_SECONDS: u64 = 5;

    /// `answer` with every `refreshPolicy.timeToLiveInSeconds` above `MAX_TTL_SECONDS` capped, at any depth. Only a
    /// value that is an unsigned number is changed. The answer is serialized again only when something changed.
    pub fn apply(answer: &[u8]) -> CapOutcome {
        let Ok(mut root) = serde_json::from_slice::<Value>(answer) else { return CapOutcome::NotJson };
        if !Self::cap(&mut root) {
            return CapOutcome::Unchanged;
        }
        match serde_json::to_vec(&root) {
            Ok(bytes) => CapOutcome::Capped(bytes),
            Err(_) => CapOutcome::Unchanged,
        }
    }

    // Caps every policy under `value`; true when one changed.
    fn cap(value: &mut Value) -> bool {
        match value {
            Value::Object(map) => {
                let mut changed = false;
                if let Some(ttl) = map.get_mut("refreshPolicy").and_then(|policy| policy.get_mut("timeToLiveInSeconds"))
                    && ttl.as_u64().is_some_and(|seconds| seconds > Self::MAX_TTL_SECONDS)
                {
                    *ttl = Value::from(Self::MAX_TTL_SECONDS);
                    changed = true;
                }
                for child in map.values_mut() {
                    changed |= Self::cap(child);
                }
                changed
            }
            Value::Array(items) => items.iter_mut().fold(false, |changed, item| Self::cap(item) | changed),
            _ => false,
        }
    }
}
