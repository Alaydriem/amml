use crate::agents::{AgentAccess, AgentAccessView, AgentError};
use tauri::State;

#[tauri::command]
pub fn agents_status(access: State<'_, AgentAccess>) -> Result<AgentAccessView, AgentError> {
    access.status()
}

#[tauri::command]
pub fn agents_set_enabled(access: State<'_, AgentAccess>, on: bool) -> Result<AgentAccessView, AgentError> {
    access.set_enabled(on)
}

#[tauri::command]
pub fn agents_rotate(access: State<'_, AgentAccess>) -> Result<AgentAccessView, AgentError> {
    access.rotate()
}
