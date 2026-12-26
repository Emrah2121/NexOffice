use std::path::Path;

use serde::Serialize;
use serde_json::{Map, Value};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_opener::OpenerExt;

use crate::db::{RecentFile, RecoveryRecord};
use crate::error::{AppError, AppResult};
use crate::state::{AppState, lock};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Boot {
    version: &'static str,
    settings: Map<String, Value>,
    recent: Vec<RecentFile>,
    recovery: Vec<RecoveryRecord>,
    files: Vec<String>,
}

#[tauri::command]
pub fn boot(state: State<'_, AppState>, utc_offset: i32) -> AppResult<Boot> {
    nex_sheets::date::set_local_offset(utc_offset.clamp(-86_400, 86_400));
    let files = std::mem::take(&mut *lock(&state.launch_files));
    let db = state.db();
    Ok(Boot {
        version: env!("CARGO_PKG_VERSION"),
        settings: db.settings()?,
        recent: db.recent()?,
        recovery: db.recovery()?,
        files: files
            .into_iter()
            .map(|p| p.to_string_lossy().into_owned())
            .collect(),
    })
}

#[tauri::command]
pub fn set_setting(state: State<'_, AppState>, key: String, value: Value) -> AppResult<()> {
    if key.len() > 64 || value.to_string().len() > 64 * 1024 {
        return Err(AppError::new("invalid", "The setting is too large."));
    }
    state.db().set_setting(&key, &value)
}

#[tauri::command]
pub fn recent_list(state: State<'_, AppState>) -> AppResult<Vec<RecentFile>> {
    state.db().recent()
}

#[tauri::command]
pub fn recent_pin(state: State<'_, AppState>, path: String, pinned: bool) -> AppResult<()> {
    state.db().pin_recent(&path, pinned)
}

#[tauri::command]
pub fn recent_remove(state: State<'_, AppState>, path: String) -> AppResult<()> {
    state.db().remove_recent(&path)
}

#[tauri::command]
pub fn recent_clear(state: State<'_, AppState>) -> AppResult<()> {
    state.db().clear_recent()
}

/// Opens a web or mail link in the user's default application.
#[tauri::command]
pub fn open_link(app: AppHandle, url: String) -> AppResult<()> {
    let lower = url.to_ascii_lowercase();
    let safe = ["http://", "https://", "mailto:"]
        .iter()
        .any(|scheme| lower.starts_with(scheme))
        && !url.chars().any(char::is_control);
    if !safe {
        return Err(AppError::new(
            "blocked_link",
            "Only web and mail links can be opened.",
        ));
    }
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|e| AppError::new("io", e.to_string()))
}

#[tauri::command]
pub fn reveal_file(app: AppHandle, state: State<'_, AppState>, path: String) -> AppResult<()> {
    state.check_grant(Path::new(&path))?;
    app.opener()
        .reveal_item_in_dir(path)
        .map_err(|e| AppError::new("io", e.to_string()))
}

/// Shows the licences of the libraries in the program, in the user's text editor.
#[tauri::command]
pub fn show_licences(app: AppHandle) -> AppResult<()> {
    let failed = |e: String| AppError::new("io", e);
    let folder = app
        .path()
        .resource_dir()
        .map_err(|e| failed(e.to_string()))?;
    let file = folder.join("THIRD_PARTY_LICENSES.txt");
    // Some editors do not accept the prefix for long paths.
    let path = file.to_string_lossy();
    let path = path.strip_prefix(r"\\?\").unwrap_or(&path);
    app.opener()
        .open_path(path, None::<&str>)
        .map_err(|e| failed(e.to_string()))
}
