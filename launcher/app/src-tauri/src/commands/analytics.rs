use crate::app::AppUsage;
use amml_launcher_analytics::AnalyticsService;
use std::sync::Arc;
use tauri::State;

#[tauri::command]
pub fn analytics_get(analytics: State<'_, Arc<AnalyticsService>>) -> bool {
    analytics.is_enabled()
}

#[tauri::command]
pub async fn analytics_set(analytics: State<'_, Arc<AnalyticsService>>, on: bool) -> Result<(), String> {
    let analytics = Arc::clone(&analytics);
    tauri::async_runtime::spawn_blocking(move || analytics.set_enabled(on).map_err(|error| error.to_string()))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
pub fn usage_page(usage: State<'_, Arc<AppUsage>>, route: String, locale: String) {
    usage.page_viewed(&route, &locale);
}
