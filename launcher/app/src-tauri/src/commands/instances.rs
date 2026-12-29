use crate::app::{AppUsage, Blocking, LauncherApp, Session};
use amml_launcher_bridge::{
    DataTargetView, ExportDefaultView, FaultView, ImportReviewView, InstanceView, NewInstanceModView, PackView,
    SettingsCopyPreviewView, WorldView,
};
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
    copy_from: Option<String>,
) -> Result<u64, FaultView> {
    Blocking::run(&session, move |s| s.create(&name, &game, preview, own_data, mods, copy_from)).await
}

#[tauri::command]
pub async fn settings_copy_preview(
    session: State<'_, Arc<Session>>,
    from: String,
    to: String,
) -> Result<SettingsCopyPreviewView, FaultView> {
    Blocking::run(&session, move |s| s.settings_copy_preview(&from, &to)).await
}

#[tauri::command]
pub async fn data_targets(session: State<'_, Arc<Session>>) -> Result<Vec<DataTargetView>, FaultView> {
    Blocking::run(&session, |s| s.data_targets()).await
}

#[tauri::command]
pub async fn instance_worlds(session: State<'_, Arc<Session>>, name: String) -> Result<Vec<WorldView>, FaultView> {
    Blocking::run(&session, move |s| s.instance_worlds(&name)).await
}

#[tauri::command]
pub async fn instance_packs(session: State<'_, Arc<Session>>, name: String) -> Result<Vec<PackView>, FaultView> {
    Blocking::run(&session, move |s| s.instance_packs(&name)).await
}

#[tauri::command]
pub async fn import_review(
    session: State<'_, Arc<Session>>,
    files: Vec<String>,
    target: String,
) -> Result<ImportReviewView, FaultView> {
    Blocking::run(&session, move |s| s.import_review(&files, &target)).await
}

#[tauri::command]
pub async fn import_start(
    session: State<'_, Arc<Session>>,
    files: Vec<String>,
    target: String,
) -> Result<u64, FaultView> {
    Blocking::run(&session, move |s| s.import_start(files, &target)).await
}

#[tauri::command]
pub async fn export_default(
    session: State<'_, Arc<Session>>,
    instance: String,
    folder: String,
) -> Result<ExportDefaultView, FaultView> {
    Blocking::run(&session, move |s| s.export_default(&instance, &folder)).await
}

#[tauri::command]
pub async fn export_start(
    session: State<'_, Arc<Session>>,
    instance: String,
    folder: String,
    dest: String,
) -> Result<u64, FaultView> {
    Blocking::run(&session, move |s| s.export_start(&instance, &folder, &dest)).await
}

#[tauri::command]
pub async fn settings_copy(session: State<'_, Arc<Session>>, from: String, to: String) -> Result<u64, FaultView> {
    Blocking::run(&session, move |s| s.settings_copy(&from, &to)).await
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
    Blocking::run(&session, move |s| LauncherApp::launch_instance(s, &usage, &name)).await
}

#[tauri::command]
pub async fn launch_fault_take(session: State<'_, Arc<Session>>) -> Result<Option<FaultView>, FaultView> {
    Blocking::run(&session, |s| Ok(s.take_launch_fault())).await
}
