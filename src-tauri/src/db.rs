//! Settings, recent files and recovery records.

use std::path::Path;

use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use serde_json::{Map, Value};

use crate::error::AppResult;

const MAX_UNPINNED: i64 = 60;

pub struct Db {
    connection: Connection,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecentFile {
    pub path: String,
    pub name: String,
    pub kind: String,
    /// Milliseconds since 1970.
    pub opened_at: i64,
    pub pinned: bool,
    pub size: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecoveryRecord {
    pub key: String,
    pub title: String,
    pub kind: String,
    pub file: String,
    pub original: Option<String>,
    pub saved_at: i64,
}

impl Db {
    pub fn open(path: &Path) -> AppResult<Self> {
        let connection = Connection::open(path)?;
        connection.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             CREATE TABLE IF NOT EXISTS settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS recent (
                path TEXT PRIMARY KEY COLLATE NOCASE, name TEXT NOT NULL, kind TEXT NOT NULL,
                opened_at INTEGER NOT NULL, pinned INTEGER NOT NULL DEFAULT 0, size INTEGER);
             CREATE TABLE IF NOT EXISTS recovery (
                key TEXT PRIMARY KEY, title TEXT NOT NULL, kind TEXT NOT NULL,
                file TEXT NOT NULL, original TEXT, saved_at INTEGER NOT NULL);",
        )?;
        Ok(Self { connection })
    }

    pub fn settings(&self) -> AppResult<Map<String, Value>> {
        let mut query = self.connection.prepare("SELECT key, value FROM settings")?;
        let rows = query.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
        let mut settings = Map::new();
        for row in rows {
            let (key, value) = row?;
            if let Ok(value) = serde_json::from_str(&value) {
                settings.insert(key, value);
            }
        }
        Ok(settings)
    }

    pub fn set_setting(&self, key: &str, value: &Value) -> AppResult<()> {
        self.connection.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            params![key, value.to_string()],
        )?;
        Ok(())
    }

    pub fn recent(&self) -> AppResult<Vec<RecentFile>> {
        let mut query = self.connection.prepare(
            "SELECT path, name, kind, opened_at, pinned, size FROM recent ORDER BY opened_at DESC",
        )?;
        let rows = query.query_map([], |r| {
            Ok(RecentFile {
                path: r.get(0)?,
                name: r.get(1)?,
                kind: r.get(2)?,
                opened_at: r.get(3)?,
                pinned: r.get(4)?,
                size: r.get(5)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn touch_recent(&self, file: &RecentFile) -> AppResult<()> {
        self.connection.execute(
            "INSERT INTO recent (path, name, kind, opened_at, pinned, size) VALUES (?1, ?2, ?3, ?4, 0, ?5)
             ON CONFLICT (path) DO UPDATE SET name = excluded.name, kind = excluded.kind,
                opened_at = excluded.opened_at, size = excluded.size",
            params![file.path, file.name, file.kind, file.opened_at, file.size],
        )?;
        self.connection.execute(
            "DELETE FROM recent WHERE pinned = 0 AND path NOT IN
                (SELECT path FROM recent WHERE pinned = 0 ORDER BY opened_at DESC LIMIT ?1)",
            [MAX_UNPINNED],
        )?;
        Ok(())
    }

    pub fn pin_recent(&self, path: &str, pinned: bool) -> AppResult<()> {
        self.connection.execute(
            "UPDATE recent SET pinned = ?2 WHERE path = ?1",
            params![path, pinned],
        )?;
        Ok(())
    }

    pub fn remove_recent(&self, path: &str) -> AppResult<()> {
        self.connection
            .execute("DELETE FROM recent WHERE path = ?1", [path])?;
        Ok(())
    }

    /// Clears the list but keeps pinned files.
    pub fn clear_recent(&self) -> AppResult<()> {
        self.connection
            .execute("DELETE FROM recent WHERE pinned = 0", [])?;
        Ok(())
    }

    pub fn put_recovery(&self, record: &RecoveryRecord) -> AppResult<()> {
        self.connection.execute(
            "INSERT OR REPLACE INTO recovery (key, title, kind, file, original, saved_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                record.key,
                record.title,
                record.kind,
                record.file,
                record.original,
                record.saved_at
            ],
        )?;
        Ok(())
    }

    pub fn recovery(&self) -> AppResult<Vec<RecoveryRecord>> {
        let mut query = self.connection.prepare(
            "SELECT key, title, kind, file, original, saved_at FROM recovery ORDER BY saved_at DESC",
        )?;
        let rows = query.query_map([], recovery_row)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn recovery_by_key(&self, key: &str) -> AppResult<Option<RecoveryRecord>> {
        Ok(self
            .connection
            .query_row(
                "SELECT key, title, kind, file, original, saved_at FROM recovery WHERE key = ?1",
                [key],
                recovery_row,
            )
            .optional()?)
    }

    pub fn delete_recovery(&self, key: &str) -> AppResult<()> {
        self.connection
            .execute("DELETE FROM recovery WHERE key = ?1", [key])?;
        Ok(())
    }
}

fn recovery_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<RecoveryRecord> {
    Ok(RecoveryRecord {
        key: r.get(0)?,
        title: r.get(1)?,
        kind: r.get(2)?,
        file: r.get(3)?,
        original: r.get(4)?,
        saved_at: r.get(5)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(path: &str, at: i64) -> RecentFile {
        RecentFile {
            path: path.into(),
            name: path.into(),
            kind: "document".into(),
            opened_at: at,
            pinned: false,
            size: Some(1),
        }
    }

    #[test]
    fn recent_files_are_ordered_pinned_and_limited() {
        let dir = tempfile::tempdir().unwrap();
        let db = Db::open(&dir.path().join("t.db")).unwrap();
        db.touch_recent(&file("C:\\A.docx", 1)).unwrap();
        db.pin_recent("c:\\a.docx", true).unwrap();
        for i in 0..80 {
            db.touch_recent(&file(&format!("f{i}"), 10 + i)).unwrap();
        }
        db.touch_recent(&file("c:\\a.DOCX", 500)).unwrap();
        let list = db.recent().unwrap();
        assert_eq!(list.len(), 61);
        assert!(list[0].pinned, "reopening keeps the pin");
        db.clear_recent().unwrap();
        assert_eq!(db.recent().unwrap().len(), 1);
    }

    #[test]
    fn settings_and_recovery_persist() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("t.db");
        let record = RecoveryRecord {
            key: "k".into(),
            title: "Doc".into(),
            kind: "document".into(),
            file: "x".into(),
            original: None,
            saved_at: 3,
        };
        {
            let db = Db::open(&path).unwrap();
            db.set_setting("theme", &"dark".into()).unwrap();
            db.put_recovery(&record).unwrap();
        }
        let db = Db::open(&path).unwrap();
        assert_eq!(db.settings().unwrap()["theme"], "dark");
        assert_eq!(db.recovery_by_key("k").unwrap(), Some(record));
        db.delete_recovery("k").unwrap();
        assert!(db.recovery().unwrap().is_empty());
    }
}
