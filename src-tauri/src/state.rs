use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use nex_core::FileFormat;

use crate::db::Db;
use crate::error::{AppError, AppResult};
use crate::sessions::Sessions;

pub struct AppState {
    db: Mutex<Db>,
    grants: Mutex<HashSet<String>>,
    pub sessions: Sessions,
    pub data_dir: PathBuf,
    /// Files named on the command line, handed over once.
    pub launch_files: Mutex<Vec<PathBuf>>,
}

/// A panic while holding one of these locks cannot leave the data half-changed.
pub fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

pub fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

pub fn files_from_args(args: impl Iterator<Item = String>, cwd: &Path) -> Vec<PathBuf> {
    args.filter(|a| !a.starts_with('-'))
        .map(|a| cwd.join(a))
        .filter(|p| FileFormat::from_path(p).is_ok() && p.is_file())
        .collect()
}

fn grant_key(path: &Path) -> Option<String> {
    // `absolute` also resolves "..", so a grant cannot be stretched to another folder.
    std::path::absolute(path)
        .ok()
        .map(|p| p.to_string_lossy().to_lowercase())
}

impl AppState {
    pub fn new(data_dir: PathBuf, launch_files: Vec<PathBuf>) -> AppResult<Self> {
        for folder in [data_dir.join("recovery"), data_dir.join("tmp")] {
            fs::create_dir_all(&folder)
                .map_err(|e| nex_core::Error::io("Creating the data folder", &folder, e))?;
        }
        clear_folder(&data_dir.join("tmp"));
        let db = Db::open(&data_dir.join("nexoffice.db"))?;
        let state = Self {
            grants: Mutex::default(),
            sessions: Sessions::default(),
            launch_files: Mutex::new(launch_files.clone()),
            data_dir,
            db: Mutex::new(db),
        };
        for file in state.db().recent()? {
            state.grant(Path::new(&file.path));
        }
        for file in launch_files {
            state.grant(&file);
        }
        Ok(state)
    }

    pub fn db(&self) -> MutexGuard<'_, Db> {
        lock(&self.db)
    }

    /// Allows the interface to name this path from now on.
    pub fn grant(&self, path: &Path) {
        if let Some(key) = grant_key(path) {
            lock(&self.grants).insert(key);
        }
    }

    pub fn check_grant(&self, path: &Path) -> AppResult<()> {
        let allowed = path.is_absolute()
            && grant_key(path).is_some_and(|key| lock(&self.grants).contains(&key));
        if allowed {
            Ok(())
        } else {
            Err(AppError::new(
                "not_granted",
                "NexOffice may only use files you chose. Open the file from the File menu.",
            ))
        }
    }

    pub fn recovery_dir(&self) -> PathBuf {
        self.data_dir.join("recovery")
    }

    pub fn temp_dir(&self) -> PathBuf {
        self.data_dir.join("tmp")
    }
}

/// Empties our own temporary folder. Files still in use are left for next time.
fn clear_folder(folder: &Path) {
    if let Ok(entries) = fs::read_dir(folder) {
        for entry in entries.flatten() {
            let _ = fs::remove_file(entry.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_granted_paths_are_allowed() {
        let dir = tempfile::tempdir().unwrap();
        let state = AppState::new(dir.path().join("data"), Vec::new()).unwrap();
        let path = dir.path().join("Docs").join("a.docx");
        assert_eq!(state.check_grant(&path).unwrap_err().code, "not_granted");
        state.grant(&path);
        state.check_grant(&path).unwrap();
        state
            .check_grant(&dir.path().join("docs").join("x").join("..").join("A.docx"))
            .unwrap();
        assert!(
            state
                .check_grant(&dir.path().join("Docs").join("b.docx"))
                .is_err()
        );
        assert!(
            state
                .check_grant(&path.join("..").join("..").join("secret.docx"))
                .is_err()
        );
        assert!(state.check_grant(Path::new("a.docx")).is_err());
    }

    #[test]
    fn arguments_are_filtered() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("a.docx"), b"x").unwrap();
        fs::write(dir.path().join("b.exe"), b"x").unwrap();
        let args = ["--flag", "a.docx", "b.exe", "missing.docx"].map(String::from);
        let files = files_from_args(args.into_iter(), dir.path());
        assert_eq!(files, [dir.path().join("a.docx")]);
    }
}
