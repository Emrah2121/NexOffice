//! Workbooks live here. The interface asks for the cells it shows and sends each edit.

use nex_sheets::{
    Applied, Area, BookInfo, CellDetail, Chart, Edit, SeriesData, Stats, Window, Workbook,
};
use serde::Serialize;
use tauri::{AppHandle, Manager};

use super::blocking;
use crate::error::{AppError, AppResult};
use crate::state::{AppState, lock};

async fn with_book<T: Send + 'static>(
    app: AppHandle,
    id: String,
    work: impl FnOnce(&mut Workbook) -> AppResult<T> + Send + 'static,
) -> AppResult<T> {
    blocking(move || {
        let session = app.state::<AppState>().sessions.get(&id)?;
        let mut session = lock(&session);
        let book = session
            .book
            .as_mut()
            .ok_or_else(|| AppError::new("invalid", "This document is not a workbook."))?;
        work(book)
    })
    .await
}

fn gone() -> AppError {
    AppError::new("invalid", "The sheet does not exist.")
}

/// The cells of several areas. Only the first result carries styles.
#[tauri::command]
pub async fn sheet_window(
    app: AppHandle,
    id: String,
    sheet: usize,
    areas: Vec<Area>,
    known: usize,
) -> AppResult<Vec<Window>> {
    with_book(app, id, move |book| {
        areas
            .iter()
            .take(64)
            .enumerate()
            .map(|(i, area)| {
                if !area.is_valid() || u64::from(area.rows()) * u64::from(area.cols()) > 100_000 {
                    return Err(AppError::new("invalid", "The range is too large."));
                }
                let known = if i == 0 { known } else { usize::MAX };
                book.window(sheet, *area, known).ok_or_else(gone)
            })
            .collect()
    })
    .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Change {
    applied: Option<Applied>,
    /// Only when more than cell contents changed.
    info: Option<BookInfo>,
    can_undo: Option<String>,
    can_redo: Option<String>,
}

fn changed(book: &Workbook, applied: Option<Applied>) -> Change {
    let info = applied
        .as_ref()
        .is_none_or(|a| a.layout)
        .then(|| book.info());
    let (can_undo, can_redo) = book.history();
    Change {
        applied,
        info,
        can_undo,
        can_redo,
    }
}

#[tauri::command]
pub async fn sheet_apply(app: AppHandle, id: String, edit: Edit) -> AppResult<Change> {
    with_book(app, id, move |book| {
        let applied = book.apply(edit)?;
        Ok(changed(book, Some(applied)))
    })
    .await
}

/// Fills a new workbook from a template. There is nothing to undo afterwards.
#[tauri::command]
pub async fn sheet_setup(app: AppHandle, id: String, edits: Vec<Edit>) -> AppResult<BookInfo> {
    with_book(app, id, move |book| {
        for edit in edits {
            book.apply(edit)?;
        }
        book.forget_history();
        Ok(book.info())
    })
    .await
}

#[tauri::command]
pub async fn sheet_undo(app: AppHandle, id: String, redo: bool) -> AppResult<Change> {
    with_book(app, id, move |book| {
        if redo {
            book.redo()
        } else {
            book.undo()
        };
        Ok(changed(book, None))
    })
    .await
}

/// Remembers the sheet in front, which is saved with the file.
#[tauri::command]
pub async fn sheet_activate(app: AppHandle, id: String, sheet: usize) -> AppResult<()> {
    with_book(app, id, move |book| {
        if !book.state.sheets.get(sheet).is_some_and(|s| s.is_visible()) {
            return Err(gone());
        }
        book.state.active = sheet;
        Ok(())
    })
    .await
}

#[derive(Serialize)]
pub struct Selected {
    detail: CellDetail,
    stats: Stats,
}

#[tauri::command]
pub async fn sheet_detail(
    app: AppHandle,
    id: String,
    sheet: usize,
    row: u32,
    col: u32,
    areas: Vec<Area>,
) -> AppResult<Selected> {
    with_book(app, id, move |book| {
        Ok(Selected {
            detail: book.detail(sheet, row, col).ok_or_else(gone)?,
            stats: book.stats(sheet, &areas),
        })
    })
    .await
}

#[tauri::command]
pub async fn sheet_text(app: AppHandle, id: String, sheet: usize, area: Area) -> AppResult<String> {
    with_book(app, id, move |book| Ok(book.copy_text(sheet, area))).await
}

/// Where Ctrl+arrow goes.
#[tauri::command]
pub async fn sheet_edge(
    app: AppHandle,
    id: String,
    sheet: usize,
    row: u32,
    col: u32,
    down: i32,
    right: i32,
) -> AppResult<(u32, u32)> {
    with_book(app, id, move |book| {
        Ok(book.edge(sheet, row, col, down.signum(), right.signum()))
    })
    .await
}

#[tauri::command]
pub async fn sheet_region(
    app: AppHandle,
    id: String,
    sheet: usize,
    row: u32,
    col: u32,
) -> AppResult<Area> {
    with_book(app, id, move |book| Ok(book.region(sheet, row, col))).await
}

#[tauri::command]
pub async fn sheet_filter_values(
    app: AppHandle,
    id: String,
    sheet: usize,
    col: u32,
) -> AppResult<Vec<(String, bool)>> {
    with_book(app, id, move |book| Ok(book.filter_values(sheet, col))).await
}

#[tauri::command]
pub async fn sheet_find(
    app: AppHandle,
    id: String,
    sheet: usize,
    text: String,
    match_case: bool,
    whole: bool,
) -> AppResult<Vec<(u32, u32)>> {
    with_book(app, id, move |book| {
        Ok(book.find(sheet, &text, match_case, whole))
    })
    .await
}

#[tauri::command]
pub async fn sheet_charts(
    app: AppHandle,
    id: String,
    charts: Vec<Chart>,
) -> AppResult<Vec<Vec<SeriesData>>> {
    with_book(app, id, move |book| {
        Ok(charts.iter().map(|c| book.chart_data(c)).collect())
    })
    .await
}
