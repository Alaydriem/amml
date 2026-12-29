use crate::agents::AccessError;
use crate::controls::{ControlsAccess, ControlsAccessView};
use tauri::State;

#[tauri::command]
pub fn controls_status(access: State<'_, ControlsAccess>) -> Result<ControlsAccessView, AccessError> {
    access.status()
}

#[tauri::command]
pub fn controls_set_enabled(access: State<'_, ControlsAccess>, on: bool) -> Result<ControlsAccessView, AccessError> {
    access.set_enabled(on)
}

#[tauri::command]
pub fn controls_rotate(access: State<'_, ControlsAccess>) -> Result<ControlsAccessView, AccessError> {
    access.rotate()
}
