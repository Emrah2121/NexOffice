//! Safe file reading and replacing.

use std::fs;
use std::io::Write;
use std::path::Path;

use crate::filetype::MAX_FILE_SIZE;
use crate::{Error, Result};

pub fn read_file(path: &Path) -> Result<Vec<u8>> {
    let meta = fs::metadata(path).map_err(|e| Error::io("Opening", path, e))?;
    if !meta.is_file() {
        return Err(Error::invalid(format!(
            "\"{}\" is not a file.",
            path.display()
        )));
    }
    if meta.len() > MAX_FILE_SIZE {
        return Err(Error::TooLarge(format!(
            "{} MB, and the limit is {} MB",
            meta.len() / 1_048_576,
            MAX_FILE_SIZE / 1_048_576
        )));
    }
    fs::read(path).map_err(|e| Error::io("Opening", path, e))
}

/// Writes to a temporary file beside `path`, flushes it, then replaces `path`.
/// If anything fails the original file is untouched.
pub fn atomic_write(path: &Path, bytes: &[u8]) -> Result<()> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .ok_or_else(|| Error::invalid("The save location is not a full path."))?;
    if let Ok(meta) = fs::metadata(path)
        && meta.permissions().readonly()
    {
        return Err(Error::io(
            "Saving",
            path,
            std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                "the file is read-only",
            ),
        ));
    }
    let mut temp = tempfile::Builder::new()
        .prefix(".nexoffice-")
        .suffix(".tmp")
        .tempfile_in(parent)
        .map_err(|e| Error::io("Saving", path, e))?;
    temp.write_all(bytes)
        .and_then(|()| temp.as_file().sync_all())
        .map_err(|e| Error::io("Saving", path, e))?;
    // Closed but still removed if anything below fails.
    let temp = temp.into_temp_path();
    if replace_keeping_metadata(&temp, path) {
        // The name is gone, so there is nothing left to remove.
        let _ = temp.keep();
        return Ok(());
    }
    temp.persist(path)
        .map_err(|e| Error::io("Saving", path, e.error))
}

/// Replaces an existing file and keeps what belongs to it: permissions, creation time and
/// marks such as "downloaded from the internet". False where Windows or the drive cannot.
#[cfg(windows)]
fn replace_keeping_metadata(temp: &Path, path: &Path) -> bool {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_ATTRIBUTE_NORMAL, ReplaceFileW, SetFileAttributesW,
    };

    if !path.is_file() {
        return false;
    }
    let wide = |p: &Path| -> Vec<u16> { p.as_os_str().encode_wide().chain([0]).collect() };
    let (new, old) = (wide(temp), wide(path));
    // SAFETY: both names are null-terminated and outlive the calls; the optional pointers may be null.
    unsafe {
        SetFileAttributesW(new.as_ptr(), FILE_ATTRIBUTE_NORMAL);
        ReplaceFileW(
            old.as_ptr(),
            new.as_ptr(),
            std::ptr::null(),
            0,
            std::ptr::null(),
            std::ptr::null(),
        ) != 0
    }
}

#[cfg(not(windows))]
fn replace_keeping_metadata(_: &Path, _: &Path) -> bool {
    false
}

/// Decodes a text file: UTF-8 (with or without BOM), UTF-16 with BOM, else Windows-1252.
pub fn decode_text(bytes: &[u8]) -> String {
    if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        return String::from_utf8_lossy(rest).into_owned();
    }
    let utf16 = |rest: &[u8], read: fn([u8; 2]) -> u16| {
        let units: Vec<u16> = rest
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| read([pair[0], pair[1]]))
            .collect();
        String::from_utf16_lossy(&units)
    };
    if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        return utf16(rest, u16::from_le_bytes);
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        return utf16(rest, u16::from_be_bytes);
    }
    match std::str::from_utf8(bytes) {
        Ok(text) => text.to_owned(),
        Err(_) => bytes.iter().map(|b| windows_1252(*b)).collect(),
    }
}

fn windows_1252(byte: u8) -> char {
    const HIGH: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž',
        '\u{8f}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}',
        'ž', 'Ÿ',
    ];
    match byte {
        0x80..=0x9F => HIGH[usize::from(byte - 0x80)],
        other => char::from(other),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atomic_write_replaces_and_leaves_no_temp_files() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.txt");
        atomic_write(&path, b"one").unwrap();
        atomic_write(&path, b"two").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"two");
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[cfg(windows)]
    #[test]
    fn saving_keeps_what_belongs_to_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.txt");
        fs::write(&path, b"one").unwrap();
        let mark = dir.path().join("a.txt:Zone.Identifier");
        fs::write(&mark, b"[ZoneTransfer]\r\nZoneId=3").unwrap();
        let created = fs::metadata(&path).unwrap().created().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(30));
        atomic_write(&path, b"two").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"two");
        assert!(fs::read(&mark).unwrap().starts_with(b"[ZoneTransfer]"));
        assert_eq!(fs::metadata(&path).unwrap().created().unwrap(), created);
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[test]
    fn failed_write_keeps_the_original() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.txt");
        fs::write(&path, b"original").unwrap();
        let mut permissions = fs::metadata(&path).unwrap().permissions();
        permissions.set_readonly(true);
        fs::set_permissions(&path, permissions.clone()).unwrap();
        let error = atomic_write(&path, b"new").unwrap_err();
        assert_eq!(error.code(), "permission_denied");
        assert_eq!(fs::read(&path).unwrap(), b"original");
        #[expect(clippy::permissions_set_readonly_false, reason = "test clean-up")]
        permissions.set_readonly(false);
        fs::set_permissions(&path, permissions).unwrap();
    }

    #[test]
    fn missing_folder_is_reported() {
        let dir = tempfile::tempdir().unwrap();
        let error = atomic_write(&dir.path().join("no/such/a.txt"), b"x").unwrap_err();
        assert_eq!(error.code(), "not_found");
    }

    #[test]
    fn text_encodings() {
        assert_eq!(decode_text("\u{feff}Salam ə".as_bytes()), "Salam ə");
        assert_eq!(decode_text(&[0xFF, 0xFE, b'h', 0, b'i', 0]), "hi");
        assert_eq!(decode_text(&[b'a', 0x80]), "a€");
    }
}
