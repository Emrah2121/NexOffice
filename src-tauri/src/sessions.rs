//! Open documents. Each keeps what the interface does not need to hold.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use nex_core::{FileFormat, MediaStore, Package};
use serde::Serialize;
use serde_json::Value;

use crate::error::{AppError, AppResult};
use crate::state::lock;

pub struct Session {
    pub format: FileFormat,
    pub path: Option<PathBuf>,
    /// Modification time when last read or written, to notice changes by other programs.
    pub modified: Option<SystemTime>,
    /// The package as opened. Saves patch it, so nothing unknown is lost.
    pub package: Option<Package>,
    pub media: MediaStore,
    /// Spreadsheets are held here, not in the interface.
    pub book: Option<nex_sheets::Workbook>,
    pub recovery_key: Option<String>,
}

impl Session {
    pub fn new(format: FileFormat) -> Self {
        Self {
            format,
            path: None,
            modified: None,
            package: None,
            media: MediaStore::default(),
            book: None,
            recovery_key: None,
        }
    }
}

/// What the interface receives when a document opens.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Opened {
    pub id: String,
    pub kind: nex_core::FileKind,
    pub format: FileFormat,
    pub path: Option<String>,
    pub name: String,
    pub read_only: bool,
    /// Has content that is not saved anywhere the user chose.
    pub dirty: bool,
    pub warnings: Vec<String>,
    pub content: Value,
}

#[derive(Default)]
pub struct Sessions {
    items: Mutex<HashMap<String, Arc<Mutex<Session>>>>,
    next: AtomicU32,
}

impl Sessions {
    pub fn add(&self, session: Session) -> String {
        let id = format!("d{}", self.next.fetch_add(1, Ordering::Relaxed) + 1);
        lock(&self.items).insert(id.clone(), Arc::new(Mutex::new(session)));
        id
    }

    pub fn get(&self, id: &str) -> AppResult<Arc<Mutex<Session>>> {
        lock(&self.items)
            .get(id)
            .cloned()
            .ok_or_else(|| AppError::new("closed", "This document is no longer open."))
    }

    pub fn remove(&self, id: &str) -> Option<Arc<Mutex<Session>>> {
        lock(&self.items).remove(id)
    }
}
