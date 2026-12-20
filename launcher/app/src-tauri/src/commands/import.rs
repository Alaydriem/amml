use crate::app::ImportInbox;
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;

// Tauri commands are free functions by framework rule. Each one only delegates.

// The import files Windows handed the launcher and the window has not taken yet; each is given once.
#[tauri::command]
pub fn import_inbox_take(inbox: State<'_, ImportInbox>) -> Vec<String> {
    inbox.take().iter().map(|path| path.display().to_string()).collect()
}

// The save dialog of an export: it starts in `folder` with `file_name`, and offers only `extension`. `None` when the
// player cancels.
#[tauri::command]
pub async fn export_pick_path(
    app: AppHandle,
    file_name: String,
    folder: String,
    extension: String,
) -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        app.dialog()
            .file()
            .set_directory(folder)
            .set_file_name(file_name)
            .add_filter("Minecraft", &[extension.as_str()])
            .blocking_save_file()
            .and_then(|file| file.into_path().ok())
            .map(|path| path.display().to_string())
    })
    .await
    .map_err(|error| error.to_string())
}

// The file picker of the Import button: `.mcpack`, `.mcaddon` and `.mcworld`, several at once. Empty when the
// player cancels.
#[tauri::command]
pub async fn import_pick_files(app: AppHandle) -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        app.dialog()
            .file()
            .add_filter("Minecraft", &["mcpack", "mcaddon", "mcworld"])
            .blocking_pick_files()
            .unwrap_or_default()
            .into_iter()
            .filter_map(|file| file.into_path().ok())
            .map(|path| path.display().to_string())
            .collect()
    })
    .await
    .map_err(|error| error.to_string())
}
