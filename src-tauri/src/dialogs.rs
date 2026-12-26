//! Native file dialogs. Every chosen path is granted here.

use std::path::PathBuf;

use nex_core::{FileFormat, FileKind};
use tauri::AppHandle;
use tauri_plugin_dialog::DialogExt;

type Filter = (&'static str, &'static [&'static str]);

fn open_filters(kind: Option<FileKind>) -> Vec<Filter> {
    let documents: Filter = ("Documents", &["docx", "dotx", "docm", "txt"]);
    let sheets: Filter = ("Spreadsheets", &["xlsx", "xltx", "xlsm", "ods", "csv"]);
    let slides: Filter = ("Presentations", &["pptx", "potx", "pptm"]);
    let pdf: Filter = ("PDF", &["pdf"]);
    match kind {
        Some(FileKind::Document) => vec![documents],
        Some(FileKind::Spreadsheet) => vec![sheets],
        Some(FileKind::Presentation) => vec![slides],
        Some(FileKind::Pdf) => vec![pdf],
        None => vec![
            (
                "All supported files",
                &[
                    "docx", "dotx", "docm", "txt", "xlsx", "xltx", "xlsm", "ods", "csv", "pptx",
                    "potx", "pptm", "pdf",
                ],
            ),
            documents,
            sheets,
            slides,
            pdf,
        ],
    }
}

/// Formats a document can be saved in. A file with macros stays in its own format, so that
/// the macros are neither lost nor mislabelled.
fn save_filters(format: FileFormat) -> Vec<Filter> {
    match format {
        FileFormat::Docm => vec![("Word macro-enabled document", &["docm"])],
        FileFormat::Xlsm => vec![("Excel macro-enabled workbook", &["xlsm"])],
        FileFormat::Pptm => vec![("PowerPoint macro-enabled presentation", &["pptm"])],
        _ => match format.kind() {
            FileKind::Document => vec![("Word document", &["docx"]), ("Plain text", &["txt"])],
            FileKind::Spreadsheet => vec![
                ("Excel workbook", &["xlsx"]),
                ("CSV (current sheet)", &["csv"]),
                ("OpenDocument spreadsheet", &["ods"]),
            ],
            FileKind::Presentation => vec![("PowerPoint presentation", &["pptx"])],
            FileKind::Pdf => vec![("PDF", &["pdf"])],
        },
    }
}

#[cfg(feature = "e2e")]
fn scripted() -> Option<Vec<PathBuf>> {
    let file = std::env::var_os("NEXOFFICE_DIALOG_FILE")?;
    let text = std::fs::read_to_string(&file).ok()?;
    let _ = std::fs::remove_file(&file);
    serde_json::from_str(&text).ok()
}

#[cfg(not(feature = "e2e"))]
fn scripted() -> Option<Vec<PathBuf>> {
    None
}

pub fn open_files(app: &AppHandle, kind: Option<FileKind>) -> Vec<PathBuf> {
    if let Some(paths) = scripted() {
        return paths;
    }
    let mut dialog = app.dialog().file().set_title("Open");
    for (name, extensions) in open_filters(kind) {
        dialog = dialog.add_filter(name, extensions);
    }
    dialog
        .blocking_pick_files()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|p| p.into_path().ok())
        .collect()
}

pub fn open_image(app: &AppHandle) -> Option<PathBuf> {
    if let Some(paths) = scripted() {
        return paths.into_iter().next();
    }
    app.dialog()
        .file()
        .set_title("Insert image")
        .add_filter("Images", &["png", "jpg", "jpeg", "gif", "bmp"])
        .blocking_pick_file()?
        .into_path()
        .ok()
}

pub fn save_file(app: &AppHandle, format: FileFormat, suggested: &str) -> Option<PathBuf> {
    if let Some(paths) = scripted() {
        return paths.into_iter().next();
    }
    let filters = save_filters(format);
    let default_extension = filters.first().and_then(|f| f.1.first()).copied();
    let mut dialog = app
        .dialog()
        .file()
        .set_title("Save as")
        .set_file_name(suggested);
    for (name, extensions) in filters {
        dialog = dialog.add_filter(name, extensions);
    }
    let mut path = dialog.blocking_save_file()?.into_path().ok()?;
    if FileFormat::from_path(&path).is_err() {
        // The user typed a name without a known extension.
        let mut name = path.file_name()?.to_os_string();
        name.push(".");
        name.push(default_extension?);
        path.set_file_name(name);
    }
    Some(path)
}
