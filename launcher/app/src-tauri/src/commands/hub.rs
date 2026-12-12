use crate::app::{HubSlot, HubStatus};
use tauri::State;

#[tauri::command]
pub fn hub_status(slot: State<'_, HubSlot>) -> HubStatus {
    match slot.status() {
        Some((url, role)) => HubStatus::new(url, role),
        None => HubStatus::unavailable(),
    }
}
