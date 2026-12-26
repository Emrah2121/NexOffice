use std::fs;
use std::path::PathBuf;

use nex_core::{FileFormat, fsx};
use serde_json::Value;
use tauri::{AppHandle, Manager, WebviewWindow};

use super::blocking;
use crate::error::{AppError, AppResult};
use crate::pdf::{self, PageSize};
use crate::sessions::{Opened, Session};
use crate::state::{AppState, lock, now_ms};

/// Prints the page's print layout to a file in our temporary folder.
async fn render(app: &AppHandle, window: &WebviewWindow, page: PageSize) -> AppResult<PathBuf> {
    let file = app
        .state::<AppState>()
        .temp_dir()
        .join(format!("print-{}.pdf", now_ms()));
    pdf::print_to_pdf(window, &file, page).await?;
    Ok(file)
}

#[tauri::command]
pub async fn export_pdf(
    app: AppHandle,
    window: WebviewWindow,
    path: PathBuf,
    page: PageSize,
) -> AppResult<()> {
    app.state::<AppState>().check_grant(&path)?;
    if FileFormat::from_path(&path)? != FileFormat::Pdf {
        return Err(AppError::new("invalid", "The file name must end in .pdf."));
    }
    let temp = render(&app, &window, page).await?;
    blocking(move || {
        let bytes = fsx::read_file(&temp)?;
        FileFormat::Pdf.validate(&bytes)?;
        fsx::atomic_write(&path, &bytes)?;
        let _ = fs::remove_file(&temp);
        Ok(())
    })
    .await
}

/// Saves a copy of an open PDF, or of a print preview.
#[tauri::command]
pub async fn copy_pdf(app: AppHandle, id: String, path: PathBuf) -> AppResult<()> {
    blocking(move || {
        let state = app.state::<AppState>();
        state.check_grant(&path)?;
        let session = state.sessions.get(&id)?;
        let source = lock(&session).path.clone();
        let source = source.ok_or_else(|| AppError::new("closed", "This file is gone."))?;
        if FileFormat::from_path(&path)? != FileFormat::Pdf {
            return Err(AppError::new("invalid", "The file name must end in .pdf."));
        }
        let bytes = fsx::read_file(&source)?;
        FileFormat::Pdf.validate(&bytes)?;
        fsx::atomic_write(&path, &bytes)?;
        Ok(())
    })
    .await
}

/// Renders the print layout and opens it as a temporary PDF document.
#[tauri::command]
pub async fn print_preview(
    app: AppHandle,
    window: WebviewWindow,
    page: PageSize,
    name: String,
) -> AppResult<Opened> {
    let file = render(&app, &window, page).await?;
    let mut session = Session::new(FileFormat::Pdf);
    session.path = Some(file);
    Ok(Opened {
        id: app.state::<AppState>().sessions.add(session),
        kind: FileFormat::Pdf.kind(),
        format: FileFormat::Pdf,
        path: None,
        name,
        read_only: true,
        dirty: false,
        warnings: Vec::new(),
        content: Value::Null,
    })
}
