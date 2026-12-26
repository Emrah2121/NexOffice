//! Lets two fingers on a touchpad reach the interface, which zooms the document with them.

use tauri::WebviewWindow;
use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Settings5;
use windows_core::Interface;

/// Tauri turns the gesture off together with the browser's own page zoom. Only the gesture is
/// wanted here; the interface stops it from enlarging anything but the document.
pub fn allow_pinch(window: &WebviewWindow) -> tauri::Result<()> {
    window.with_webview(|webview| {
        // SAFETY: COM calls on the webview's own thread, on interfaces Tauri keeps alive for the
        // duration of this closure.
        let result = unsafe {
            (|| -> windows_core::Result<()> {
                let settings = webview.controller().CoreWebView2()?.Settings()?;
                let settings: ICoreWebView2Settings5 = settings.cast()?;
                settings.SetIsPinchZoomEnabled(true)
            })()
        };
        if let Err(error) = result {
            // Zooming with the wheel and the buttons still works.
            eprintln!("The touchpad gesture is not available: {error}");
        }
    })
}
