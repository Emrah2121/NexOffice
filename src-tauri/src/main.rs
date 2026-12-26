#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod db;
mod dialogs;
mod error;
mod media;
mod pdf;
mod sessions;
mod state;
mod touchpad;

use std::path::PathBuf;

use tauri::webview::NewWindowResponse;
use tauri::{DragDropEvent, Emitter, Manager, WindowEvent};

use crate::state::AppState;

/// Sent to the interface with file paths to open.
const OPEN_FILES: &str = "open-files";

fn main() {
    // A separate data folder means an isolated run, which must not join the user's instance.
    let isolated = std::env::var_os("NEXOFFICE_DATA_DIR").map(PathBuf::from);
    let mut builder = tauri::Builder::default();
    if isolated.is_none() {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, args, cwd| {
            let files =
                state::files_from_args(args.into_iter().skip(1), std::path::Path::new(&cwd));
            open_in_window(app, files);
        }));
    }
    let result = builder
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .register_asynchronous_uri_scheme_protocol("nexmedia", |ctx, request, responder| {
            let app = ctx.app_handle().clone();
            tauri::async_runtime::spawn_blocking(move || {
                responder.respond(media::respond(&app.state::<AppState>(), &request));
            });
        })
        .setup(move |app| {
            let data_dir = match &isolated {
                Some(dir) => dir.clone(),
                None => app.path().app_local_data_dir()?,
            };
            let cwd = std::env::current_dir().unwrap_or_default();
            let files = state::files_from_args(std::env::args().skip(1), &cwd);
            app.manage(AppState::new(data_dir, files)?);
            // Paste in menus reads the clipboard; without this the webview would ask each time.
            for window in &app.config().app.windows {
                let window = tauri::WebviewWindowBuilder::from_config(app, window)?
                    .enable_clipboard_access()
                    // The window shows NexOffice and nothing else. Links open in the browser.
                    .on_navigation(is_own_page)
                    .on_new_window(|_, _| NewWindowResponse::Deny)
                    .build()?;
                touchpad::allow_pinch(&window)?;
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::DragDrop(DragDropEvent::Drop { paths, .. }) = event {
                open_in_window(window.app_handle(), paths.clone());
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::app::boot,
            commands::app::set_setting,
            commands::app::recent_list,
            commands::app::recent_pin,
            commands::app::recent_remove,
            commands::app::recent_clear,
            commands::app::open_link,
            commands::app::reveal_file,
            commands::app::show_licences,
            commands::files::pick_open,
            commands::files::pick_save,
            commands::files::doc_open,
            commands::files::doc_new,
            commands::files::doc_save,
            commands::files::doc_close,
            commands::files::doc_snapshot,
            commands::files::file_info,
            commands::files::recovery_open,
            commands::files::recovery_discard,
            commands::files::pick_image,
            commands::files::add_image,
            commands::files::copy_image,
            commands::print::export_pdf,
            commands::print::copy_pdf,
            commands::print::print_preview,
            commands::sheets::sheet_window,
            commands::sheets::sheet_apply,
            commands::sheets::sheet_setup,
            commands::sheets::sheet_undo,
            commands::sheets::sheet_activate,
            commands::sheets::sheet_detail,
            commands::sheets::sheet_text,
            commands::sheets::sheet_edge,
            commands::sheets::sheet_region,
            commands::sheets::sheet_filter_values,
            commands::sheets::sheet_find,
            commands::sheets::sheet_charts,
        ])
        .run(tauri::generate_context!());
    if let Err(error) = result {
        eprintln!("NexOffice could not start: {error}");
        std::process::exit(1);
    }
}

fn is_own_page(url: &tauri::Url) -> bool {
    let origin = (url.scheme(), url.host_str(), url.port());
    matches!(origin, ("http", Some("tauri.localhost"), None))
        || cfg!(debug_assertions) && matches!(origin, ("http", Some("localhost"), Some(1420)))
}

fn open_in_window(app: &tauri::AppHandle, files: Vec<PathBuf>) {
    let state = app.state::<AppState>();
    let paths: Vec<String> = files
        .into_iter()
        .map(|p| {
            state.grant(&p);
            p.to_string_lossy().into_owned()
        })
        .collect();
    if let Some(window) = app.get_webview_window("main") {
        // The window may be closing; there is nothing useful to do if these fail.
        let _ = window.unminimize();
        let _ = window.set_focus();
        let _ = window.emit(OPEN_FILES, paths);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_stays_in_the_application() {
        let allowed = |url: &str| is_own_page(&url.parse().unwrap());
        assert!(allowed("http://tauri.localhost/index.html"));
        for url in [
            "https://example.com/",
            "http://tauri.localhost.example.com/",
            "http://tauri.localhost:81/",
            "http://user@example.com/tauri.localhost",
            "file:///C:/Windows/win.ini",
            "data:text/html,x",
            "javascript:alert(1)",
        ] {
            assert!(!allowed(url), "{url}");
        }
    }
}
