pub mod app;
pub mod files;
pub mod print;
pub mod sheets;

use crate::error::{AppError, AppResult};

/// Runs file and parsing work away from the main thread. A panic becomes an error message,
/// so one bad file cannot take the application down.
pub async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> AppResult<T> + Send + 'static,
) -> AppResult<T> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .unwrap_or_else(|_| {
            Err(AppError::new(
                "internal",
                "NexOffice ran into an unexpected problem with this file.",
            ))
        })
}
