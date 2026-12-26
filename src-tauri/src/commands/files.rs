use std::fs;
use std::path::{Path, PathBuf};

use nex_core::media::image_size;
use nex_core::{FileFormat, FileKind, Package, fsx};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{AppHandle, Manager};

use super::blocking;
use crate::db::{RecentFile, RecoveryRecord};
use crate::dialogs;
use crate::error::{AppError, AppResult};
use crate::sessions::{Opened, Session};
use crate::state::{AppState, file_name, lock, now_ms};

/// Content sent by the interface for saving. Workbooks live in Rust and send nothing.
type Content = Option<Value>;

#[tauri::command]
pub async fn pick_open(app: AppHandle, kind: Option<FileKind>) -> AppResult<Vec<String>> {
    blocking(move || {
        let state = app.state::<AppState>();
        Ok(dialogs::open_files(&app, kind)
            .into_iter()
            .map(|p| {
                state.grant(&p);
                p.to_string_lossy().into_owned()
            })
            .collect())
    })
    .await
}

#[tauri::command]
pub async fn pick_save(
    app: AppHandle,
    format: FileFormat,
    suggested: String,
) -> AppResult<Option<String>> {
    blocking(move || {
        Ok(dialogs::save_file(&app, format, &suggested).map(|p| {
            app.state::<AppState>().grant(&p);
            p.to_string_lossy().into_owned()
        }))
    })
    .await
}

/// Reads a file into a new session and returns what the interface needs.
fn load(state: &AppState, path: &Path) -> AppResult<(Session, Value, Vec<String>)> {
    let format = FileFormat::from_path(path)?;
    let mut session = Session::new(format);
    session.path = Some(path.to_path_buf());
    session.modified = modified(path);
    let mut warnings = Vec::new();
    let content = if format == FileFormat::Pdf {
        // Only the start is needed to check the type; pages are read from disk on demand.
        use std::io::Read;
        let mut head = Vec::new();
        fs::File::open(path)
            .and_then(|f| f.take(1024).read_to_end(&mut head))
            .map_err(|e| nex_core::Error::io("Opening", path, e))?;
        format.validate(&head)?;
        Value::Null
    } else {
        let bytes = fsx::read_file(path)?;
        format.validate(&bytes)?;
        match format {
            FileFormat::Txt => serde_json::to_value(nex_writer::read_text(&bytes)?)?,
            FileFormat::Docx | FileFormat::Docm => {
                let package = Package::open(bytes)?.from_template()?;
                let (file, notes) = nex_writer::read_docx(&package, &mut session.media)?;
                warnings.extend(notes);
                session.package = Some(package);
                serde_json::to_value(file)?
            }
            FileFormat::Csv => {
                let loaded = nex_sheets::csv::read(&bytes)?;
                keep_book(&mut session, loaded, &mut warnings)?
            }
            FileFormat::Ods => {
                let loaded = nex_sheets::ods::read(&Package::open(bytes)?)?;
                keep_book(&mut session, loaded, &mut warnings)?
            }
            FileFormat::Xlsx | FileFormat::Xlsm => {
                let package = Package::open(bytes)?.from_template()?;
                let loaded = nex_sheets::xlsx::read(&package, &mut session.media)?;
                session.package = Some(package);
                keep_book(&mut session, loaded, &mut warnings)?
            }
            FileFormat::Pptx | FileFormat::Pptm => {
                let package = Package::open(bytes)?.from_template()?;
                let (deck, notes) = nex_slides::read_pptx(&package, &mut session.media)?;
                warnings.extend(notes);
                session.package = Some(package);
                serde_json::to_value(deck)?
            }
            FileFormat::Pdf => {
                return Err(AppError::new(
                    "unsupported_type",
                    "This kind of file cannot be opened yet.",
                ));
            }
        }
    };
    if format.has_macros() {
        warnings.push(
            "This file contains macros. NexOffice never runs them; they are kept when you save."
                .into(),
        );
    }
    let extension = path
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    if matches!(extension.as_str(), "dotx" | "xltx" | "potx") {
        // Opening a template starts a new document from it.
        session.path = None;
        session.modified = None;
    }
    let _ = state;
    Ok((session, content, warnings))
}

fn keep_book(
    session: &mut Session,
    loaded: nex_sheets::Loaded,
    warnings: &mut Vec<String>,
) -> AppResult<Value> {
    warnings.extend(loaded.warnings);
    let info = serde_json::to_value(loaded.book.info())?;
    session.book = Some(loaded.book);
    Ok(info)
}

/// Builds the bytes for saving a session in `format`.
fn build(
    session: &Session,
    format: FileFormat,
    content: Content,
) -> AppResult<(Vec<u8>, Vec<String>)> {
    if session.format.has_macros() != format.has_macros() {
        return Err(AppError::new(
            "invalid",
            "A file with macros can only be saved in its own macro-enabled format.",
        ));
    }
    if let Some(book) = &session.book {
        return Ok(match format {
            FileFormat::Csv => nex_sheets::csv::write(book, book.state.active),
            FileFormat::Ods => nex_sheets::ods::write(book)?,
            _ => nex_sheets::xlsx::write(book, session.package.as_ref(), &session.media)?,
        });
    }
    let content = content.ok_or_else(|| AppError::new("invalid", "Nothing to save."))?;
    Ok(match format {
        FileFormat::Txt => {
            let file: nex_writer::WriterFile = serde_json::from_value(content)?;
            nex_writer::write_text(&file)
        }
        FileFormat::Docx | FileFormat::Docm => {
            let file: nex_writer::WriterFile = serde_json::from_value(content)?;
            nex_writer::write_docx(&file, session.package.as_ref(), &session.media)?
        }
        FileFormat::Pptx | FileFormat::Pptm => {
            let deck: nex_slides::Deck = serde_json::from_value(content)?;
            nex_slides::write_pptx(&deck, session.package.as_ref(), &session.media)?
        }
        _ => {
            return Err(AppError::new(
                "unsupported_type",
                "This format cannot be saved.",
            ));
        }
    })
}

pub fn modified(path: &Path) -> Option<std::time::SystemTime> {
    fs::metadata(path).and_then(|m| m.modified()).ok()
}

fn remember(state: &AppState, path: &Path, kind: FileKind) -> AppResult<()> {
    state.db().touch_recent(&RecentFile {
        path: path.to_string_lossy().into_owned(),
        name: file_name(path),
        kind: kind.as_str().into(),
        opened_at: now_ms(),
        pinned: false,
        size: fs::metadata(path).ok().map(|m| m.len() as i64),
    })
}

#[tauri::command]
pub async fn doc_open(app: AppHandle, path: PathBuf) -> AppResult<Opened> {
    blocking(move || {
        let state = app.state::<AppState>();
        state.check_grant(&path)?;
        let (session, content, warnings) = load(&state, &path)?;
        remember(&state, &path, session.format.kind())?;
        let read_only = fs::metadata(&path).is_ok_and(|m| m.permissions().readonly());
        let opened_path = session
            .path
            .as_ref()
            .map(|p| p.to_string_lossy().into_owned());
        let format = session.format;
        Ok(Opened {
            id: state.sessions.add(session),
            kind: format.kind(),
            format,
            path: opened_path,
            name: file_name(&path),
            read_only,
            dirty: false,
            warnings,
            content,
        })
    })
    .await
}

#[tauri::command]
pub async fn doc_new(app: AppHandle, kind: FileKind, name: String) -> AppResult<Opened> {
    blocking(move || {
        let mut book = None;
        let (format, content) = match kind {
            FileKind::Document => (
                FileFormat::Docx,
                serde_json::to_value(nex_writer::blank()?)?,
            ),
            FileKind::Spreadsheet => {
                let blank = nex_sheets::Workbook::blank();
                let info = serde_json::to_value(blank.info())?;
                book = Some(blank);
                (FileFormat::Xlsx, info)
            }
            FileKind::Presentation => (
                FileFormat::Pptx,
                serde_json::to_value(nex_slides::blank()?)?,
            ),
            FileKind::Pdf => {
                return Err(AppError::new("invalid", "This kind cannot be created."));
            }
        };
        let mut session = Session::new(format);
        session.book = book;
        Ok(Opened {
            id: app.state::<AppState>().sessions.add(session),
            kind,
            format,
            path: None,
            name,
            read_only: false,
            dirty: false,
            warnings: Vec::new(),
            content,
        })
    })
    .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Saved {
    path: String,
    name: String,
    format: FileFormat,
    warnings: Vec<String>,
}

#[tauri::command]
pub async fn doc_save(
    app: AppHandle,
    id: String,
    path: PathBuf,
    content: Content,
    overwrite_changes: bool,
) -> AppResult<Saved> {
    blocking(move || {
        let state = app.state::<AppState>();
        state.check_grant(&path)?;
        let format = FileFormat::from_path(&path)?;
        let session = state.sessions.get(&id)?;
        let mut session = lock(&session);
        if format.kind() != session.format.kind() {
            return Err(AppError::new(
                "invalid",
                "Choose a file type that suits this document.",
            ));
        }
        let same_file = session.path.as_deref() == Some(path.as_path());
        if same_file && !overwrite_changes {
            let now = modified(&path);
            if now.is_some() && now != session.modified {
                return Err(AppError::new(
                    "changed_on_disk",
                    "Another program changed this file after you opened it.",
                ));
            }
        }
        let (bytes, warnings) = build(&session, format, content)?;
        format.validate(&bytes)?;
        fsx::atomic_write(&path, &bytes)?;
        session.modified = modified(&path);
        session.path = Some(path.clone());
        session.format = format;
        if let Some(key) = session.recovery_key.take() {
            discard(&state, &key)?;
        }
        remember(&state, &path, format.kind())?;
        Ok(Saved {
            name: file_name(&path),
            path: path.to_string_lossy().into_owned(),
            format,
            warnings,
        })
    })
    .await
}

/// Closes a document. Its recovery copy goes too, since the user decided about the changes.
#[tauri::command]
pub async fn doc_close(app: AppHandle, id: String) -> AppResult<()> {
    blocking(move || {
        let state = app.state::<AppState>();
        if let Some(session) = state.sessions.remove(&id) {
            let session = lock(&session);
            if let Some(key) = &session.recovery_key {
                discard(&state, key)?;
            }
            // Print previews live in our temporary folder.
            if let Some(path) = &session.path
                && path.starts_with(state.temp_dir())
            {
                let _ = fs::remove_file(path);
            }
        }
        Ok(())
    })
    .await
}

/// Writes a recovery copy, in the document's own format.
#[tauri::command]
pub async fn doc_snapshot(
    app: AppHandle,
    id: String,
    title: String,
    content: Content,
) -> AppResult<()> {
    blocking(move || {
        let state = app.state::<AppState>();
        let session = state.sessions.get(&id)?;
        let mut session = lock(&session);
        // Text and CSV would lose formatting that is only in memory.
        let (format, extension) = match session.format {
            FileFormat::Docm => (FileFormat::Docm, "docm"),
            FileFormat::Xlsm => (FileFormat::Xlsm, "xlsm"),
            FileFormat::Pptm => (FileFormat::Pptm, "pptm"),
            other => match other.kind() {
                FileKind::Document => (FileFormat::Docx, "docx"),
                FileKind::Spreadsheet => (FileFormat::Xlsx, "xlsx"),
                FileKind::Presentation => (FileFormat::Pptx, "pptx"),
                FileKind::Pdf => return Ok(()),
            },
        };
        let (bytes, _) = build(&session, format, content)?;
        let key = session
            .recovery_key
            .get_or_insert_with(|| format!("{}-{id}", now_ms()))
            .clone();
        let file = state.recovery_dir().join(format!("{key}.{extension}"));
        fsx::atomic_write(&file, &bytes)?;
        state.db().put_recovery(&RecoveryRecord {
            key,
            title,
            kind: format.kind().as_str().into(),
            file: file.to_string_lossy().into_owned(),
            original: session
                .path
                .as_ref()
                .map(|p| p.to_string_lossy().into_owned()),
            saved_at: now_ms(),
        })
    })
    .await
}

fn discard(state: &AppState, key: &str) -> AppResult<()> {
    let record = state.db().recovery_by_key(key)?;
    if let Some(record) = record {
        let file = PathBuf::from(&record.file);
        if file.parent() == Some(state.recovery_dir().as_path()) {
            let _ = fs::remove_file(file);
        }
        state.db().delete_recovery(key)?;
    }
    Ok(())
}

/// Opens a recovery copy as an unsaved document. The original file is not touched.
#[tauri::command]
pub async fn recovery_open(app: AppHandle, key: String) -> AppResult<Opened> {
    blocking(move || {
        let state = app.state::<AppState>();
        let record = state
            .db()
            .recovery_by_key(&key)?
            .ok_or_else(|| AppError::new("not_found", "The recovery copy no longer exists."))?;
        let (mut session, content, warnings) = load(&state, Path::new(&record.file))?;
        session.path = None;
        session.modified = None;
        session.recovery_key = Some(key);
        let format = session.format;
        Ok(Opened {
            id: state.sessions.add(session),
            kind: format.kind(),
            format,
            path: None,
            name: record.title,
            read_only: false,
            dirty: true,
            warnings,
            content,
        })
    })
    .await
}

#[tauri::command]
pub async fn recovery_discard(app: AppHandle, key: String) -> AppResult<()> {
    blocking(move || discard(&app.state::<AppState>(), &key)).await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileInfo {
    path: String,
    size: u64,
    modified_at: Option<i64>,
    created_at: Option<i64>,
    read_only: bool,
}

#[tauri::command]
pub async fn file_info(app: AppHandle, path: PathBuf) -> AppResult<FileInfo> {
    blocking(move || {
        app.state::<AppState>().check_grant(&path)?;
        let meta =
            fs::metadata(&path).map_err(|e| nex_core::Error::io("Reading details", &path, e))?;
        let ms = |t: std::io::Result<std::time::SystemTime>| {
            t.ok()?
                .duration_since(std::time::UNIX_EPOCH)
                .ok()
                .map(|d| d.as_millis() as i64)
        };
        Ok(FileInfo {
            path: path.to_string_lossy().into_owned(),
            size: meta.len(),
            modified_at: ms(meta.modified()),
            created_at: ms(meta.created()),
            read_only: meta.permissions().readonly(),
        })
    })
    .await
}

#[derive(Serialize, Deserialize)]
pub struct ImageRef {
    media: String,
    /// Pixels.
    width: u32,
    height: u32,
}

fn store_image(state: &AppState, id: &str, bytes: Vec<u8>) -> AppResult<ImageRef> {
    let (width, height) = image_size(&bytes)
        .filter(|(w, h)| *w > 0 && *h > 0)
        .ok_or_else(|| AppError::new("unsupported_type", "This image format cannot be used."))?;
    let session = state.sessions.get(id)?;
    let media = lock(&session).media.add(bytes, None)?;
    Ok(ImageRef {
        media,
        width,
        height,
    })
}

#[tauri::command]
pub async fn pick_image(app: AppHandle, id: String) -> AppResult<Option<ImageRef>> {
    blocking(move || {
        let Some(path) = dialogs::open_image(&app) else {
            return Ok(None);
        };
        let bytes = fsx::read_file(&path)?;
        store_image(&app.state::<AppState>(), &id, bytes).map(Some)
    })
    .await
}

/// Stores a pasted image. The bytes are the raw request body; the document id is a header.
#[tauri::command]
pub async fn add_image(app: AppHandle, request: tauri::ipc::Request<'_>) -> AppResult<ImageRef> {
    let tauri::ipc::InvokeBody::Raw(bytes) = request.body() else {
        return Err(AppError::new("invalid", "Expected image data."));
    };
    let bytes = bytes.clone();
    let id = request
        .headers()
        .get("x-document")
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
        .to_owned();
    blocking(move || store_image(&app.state::<AppState>(), &id, bytes)).await
}

/// Copies an image between open documents, for pasting.
#[tauri::command]
pub async fn copy_image(
    app: AppHandle,
    from: String,
    media: String,
    to: String,
) -> AppResult<ImageRef> {
    blocking(move || {
        let state = app.state::<AppState>();
        let source = state.sessions.get(&from)?;
        let bytes = lock(&source)
            .media
            .get(&media)
            .map(|m| m.bytes.to_vec())
            .ok_or_else(|| AppError::new("not_found", "The image is no longer available."))?;
        store_image(&state, &to, bytes)
    })
    .await
}
