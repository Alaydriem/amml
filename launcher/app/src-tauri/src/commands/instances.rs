use crate::app::{AppUsage, Blocking, Session};
use amml_launcher_bridge::{FaultView, InstanceView, NewInstanceModView};
use std::sync::Arc;
use tauri::State;

// Tauri commands are free functions by framework rule. Each one only delegates to one bridge call.

#[tauri::command]
pub async fn instances_list(session: State<'_, Arc<Session>>) -> Result<Vec<InstanceView>, FaultView> {
    Blocking::run(&session, |s| s.instances()).await
}

#[tauri::command]
pub async fn instance_get(session: State<'_, Arc<Session>>, name: String) -> Result<InstanceView, FaultView> {
    Blocking::run(&session, move |s| s.instance(&name)).await
}

#[tauri::command]
pub async fn instance_create(
    session: State<'_, Arc<Session>>,
    name: String,
    game: String,
    preview: bool,
    own_data: bool,
    mods: Vec<String>,
) -> Result<u64, FaultView> {
    Blocking::run(&session, move |s| s.create(&name, &game, preview, own_data, mods)).await
}

#[tauri::command]
pub async fn new_instance_mods(
    session: State<'_, Arc<Session>>,
    game: String,
) -> Result<Vec<NewInstanceModView>, FaultView> {
    Blocking::run(&session, move |s| s.new_instance_mods(&game)).await
}

#[tauri::command]
pub async fn instance_delete(session: State<'_, Arc<Session>>, name: String, confirm: String) -> Result<(), FaultView> {
    Blocking::run(&session, move |s| s.delete(&name, &confirm)).await
}

#[tauri::command]
pub async fn instance_launch(
    session: State<'_, Arc<Session>>,
    usage: State<'_, Arc<AppUsage>>,
    name: String,
) -> Result<(), FaultView> {
    let usage = Arc::clone(usage.inner());
    Blocking::run(&session, move |s| {
        let before = usage.instance(&name);
        let result = s.launch(&name).map(|_| ());
        usage.launch_done(before.as_ref(), &result);
        result
    })
    .await
}
