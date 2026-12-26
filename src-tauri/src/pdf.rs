//! PDF output through WebView2, which already has the fonts and layout.

use std::path::Path;
use std::sync::mpsc;
use std::time::Duration;

use serde::Deserialize;
use tauri::WebviewWindow;
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_PRINT_ORIENTATION_PORTRAIT, ICoreWebView2_7, ICoreWebView2Environment6,
};
use webview2_com::PrintToPdfCompletedHandler;
use windows_core::{HSTRING, Interface};

use crate::commands::blocking;
use crate::error::{AppError, AppResult};

/// Page size in millimetres. Margins come from the print style sheet.
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct PageSize {
    width: f64,
    height: f64,
}

const TIMEOUT: Duration = Duration::from_secs(180);

pub async fn print_to_pdf(window: &WebviewWindow, file: &Path, page: PageSize) -> AppResult<()> {
    let valid = |v: f64| (10.0..=2000.0).contains(&v);
    if !valid(page.width) || !valid(page.height) {
        return Err(AppError::new("invalid", "The page size is not valid."));
    }
    let (sender, receiver) = mpsc::channel::<Result<(), String>>();
    let target = HSTRING::from(file.as_os_str());
    window.with_webview(move |webview| {
        let done = sender.clone();
        // SAFETY: these are COM calls on the webview's own (main) thread, on interfaces that
        // Tauri keeps alive for the duration of this closure. WebView2 holds its own
        // reference to the completion handler.
        let started = unsafe {
            (|| -> windows_core::Result<()> {
                let environment: ICoreWebView2Environment6 = webview.environment().cast()?;
                let settings = environment.CreatePrintSettings()?;
                settings.SetOrientation(COREWEBVIEW2_PRINT_ORIENTATION_PORTRAIT)?;
                settings.SetPageWidth(page.width / 25.4)?;
                settings.SetPageHeight(page.height / 25.4)?;
                settings.SetMarginTop(0.0)?;
                settings.SetMarginBottom(0.0)?;
                settings.SetMarginLeft(0.0)?;
                settings.SetMarginRight(0.0)?;
                settings.SetShouldPrintBackgrounds(true)?;
                settings.SetShouldPrintHeaderAndFooter(false)?;
                let core: ICoreWebView2_7 = webview.controller().CoreWebView2()?.cast()?;
                let handler = PrintToPdfCompletedHandler::create(Box::new(move |status, ok| {
                    let result = match status {
                        Err(error) => Err(error.message()),
                        Ok(()) if !ok => Err("the page could not be printed".into()),
                        Ok(()) => Ok(()),
                    };
                    // The receiver is gone only if we timed out.
                    let _ = done.send(result);
                    Ok(())
                }));
                core.PrintToPdf(&target, &settings, &handler)
            })()
        };
        if let Err(error) = started {
            let _ = sender.send(Err(error.message()));
        }
    })?;
    blocking(move || match receiver.recv_timeout(TIMEOUT) {
        Ok(Ok(())) => Ok(()),
        Ok(Err(detail)) => Err(AppError::new(
            "print",
            format!("Creating the PDF failed: {detail}"),
        )),
        Err(_) => Err(AppError::new("print", "Creating the PDF took too long.")),
    })
    .await
}
