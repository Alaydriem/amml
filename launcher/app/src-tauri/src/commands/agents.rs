use crate::agents::{AccessError, AgentAccess, AgentAccessView};
use tauri::State;

#[tauri::command]
pub fn agents_status(access: State<'_, AgentAccess>) -> Result<AgentAccessView, AccessError> {
    access.status()
}

#[tauri::command]
pub fn agents_set_enabled(access: State<'_, AgentAccess>, on: bool) -> Result<AgentAccessView, AccessError> {
    access.set_enabled(on)
}

#[tauri::command]
pub fn agents_rotate(access: State<'_, AgentAccess>) -> Result<AgentAccessView, AccessError> {
    access.rotate()
}
