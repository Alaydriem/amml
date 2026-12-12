use crate::{AnalyticsError, CommonProperties, EventPoster, InstallIdentity, UsageEvent};
use serde_json::{Map, Value, json};
use std::sync::Arc;

// Sends usage events to PostHog in batches.
pub struct PostHogClient {
    url: String,
    key: String,
    poster: Arc<dyn EventPoster>,
}

impl PostHogClient {
    pub const CHUNK: usize = 25;

    pub fn new(host: String, key: String, poster: Arc<dyn EventPoster>) -> PostHogClient {
        PostHogClient { url: format!("{}/batch/", host.trim_end_matches('/')), key, poster }
    }

    // Posts the events in chunks. A failed chunk is logged and not retried. Gives the number of chunks sent.
    pub fn send(
        &self,
        events: &[UsageEvent],
        identity: &InstallIdentity,
        session_id: &str,
        common: &CommonProperties,
    ) -> usize {
        let mut sent = 0;
        for chunk in events.chunks(Self::CHUNK) {
            let batch: Vec<Value> =
                chunk.iter().map(|event| Self::entry(event, identity, session_id, common)).collect();
            let body = json!({ "api_key": self.key, "batch": batch }).to_string();
            match self.post(&body) {
                Ok(()) => sent += 1,
                Err(error) => curia::warn!("a usage batch was not sent", { error: error.to_string() }),
            }
        }
        sent
    }

    fn post(&self, body: &str) -> Result<(), AnalyticsError> {
        self.poster.post(&self.url, body)
    }

    // The common keys are set after the event's own, so they win.
    fn entry(event: &UsageEvent, identity: &InstallIdentity, session_id: &str, common: &CommonProperties) -> Value {
        let mut properties: Map<String, Value> =
            event.properties.iter().map(|(key, value)| (key.clone(), value.clone())).collect();
        properties.insert("app_version".into(), json!(common.app_version));
        properties.insert("built_on".into(), json!(common.built_on));
        properties.insert("install_kind".into(), json!(common.install_kind));
        properties.insert("$os".into(), json!("Windows"));
        properties.insert("$os_version".into(), json!(common.os_version));
        properties.insert("is_debug".into(), json!(common.is_debug));
        properties.insert("first_run".into(), json!(identity.first_run));
        properties.insert("install_date".into(), json!(identity.install_date));
        properties.insert("session_id".into(), json!(session_id));
        properties.insert("$lib".into(), json!("amml-launcher"));
        properties.insert("$process_person_profile".into(), json!(false));
        json!({
            "event": event.name,
            "distinct_id": identity.id,
            "timestamp": event.timestamp,
            "properties": properties,
        })
    }
}
