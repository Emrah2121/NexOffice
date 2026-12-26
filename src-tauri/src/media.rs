//! Serves images and PDF bytes to the webview by document id. Paths are never exposed.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};

use nex_core::FileFormat;
use tauri::http::{Request, Response, StatusCode, header};

use crate::commands::files::modified;
use crate::state::{AppState, lock};

const MAX_CHUNK: u64 = 4 * 1024 * 1024;

type Reply = Response<Vec<u8>>;

fn plain(status: StatusCode) -> Reply {
    let mut reply = Response::new(Vec::new());
    *reply.status_mut() = status;
    reply
}

pub fn respond(state: &AppState, request: &Request<Vec<u8>>) -> Reply {
    let mut reply = serve(state, request).unwrap_or_else(plain);
    let origin = request
        .headers()
        .get(header::ORIGIN)
        .and_then(|o| o.to_str().ok());
    if let Some(origin @ ("http://tauri.localhost" | "http://localhost:1420")) = origin {
        let headers = reply.headers_mut();
        if let Ok(value) = origin.parse() {
            headers.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, value);
        }
        headers.insert(
            header::ACCESS_CONTROL_EXPOSE_HEADERS,
            header::HeaderValue::from_static("Content-Range, Content-Length, Accept-Ranges"),
        );
        headers.insert(
            header::ACCESS_CONTROL_ALLOW_HEADERS,
            header::HeaderValue::from_static("Range"),
        );
    }
    reply
}

fn serve(state: &AppState, request: &Request<Vec<u8>>) -> Result<Reply, StatusCode> {
    if request.method() == "OPTIONS" {
        return Ok(plain(StatusCode::NO_CONTENT));
    }
    let mut parts = request.uri().path().trim_start_matches('/').split('/');
    let (Some(doc), Some(item), None) = (parts.next(), parts.next(), parts.next()) else {
        return Err(StatusCode::BAD_REQUEST);
    };
    let session = state.sessions.get(doc).map_err(|_| StatusCode::NOT_FOUND)?;
    if item == "file" {
        let path = {
            let session = lock(&session);
            if session.format != FileFormat::Pdf {
                return Err(StatusCode::NOT_FOUND);
            }
            let path = session.path.clone().ok_or(StatusCode::NOT_FOUND)?;
            // Parts of two different files must never be mixed.
            if session.modified.is_some() && session.modified != modified(&path) {
                return Err(StatusCode::CONFLICT);
            }
            path
        };
        let range = request
            .headers()
            .get(header::RANGE)
            .and_then(|r| r.to_str().ok());
        return file_range(&path, range);
    }
    let session = lock(&session);
    let media = session.media.get(item).ok_or(StatusCode::NOT_FOUND)?;
    Response::builder()
        .header(header::CONTENT_TYPE, media.mime)
        .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
        .header(header::CACHE_CONTROL, "private, max-age=3600")
        .body(media.bytes.to_vec())
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

fn file_range(path: &std::path::Path, range: Option<&str>) -> Result<Reply, StatusCode> {
    let mut file = File::open(path).map_err(|_| StatusCode::NOT_FOUND)?;
    let length = file
        .metadata()
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .len();
    let builder = Response::builder()
        .header(header::CONTENT_TYPE, "application/pdf")
        .header(header::ACCEPT_RANGES, "bytes")
        .header(header::CACHE_CONTROL, "no-store");
    let (status, start, count) = match range.map(|r| parse_range(r, length)) {
        None => (StatusCode::OK, 0, length),
        Some(Some((start, end))) => (
            StatusCode::PARTIAL_CONTENT,
            start,
            (end - start + 1).min(MAX_CHUNK),
        ),
        Some(None) => return Err(StatusCode::RANGE_NOT_SATISFIABLE),
    };
    let mut body = Vec::with_capacity(count as usize);
    file.seek(SeekFrom::Start(start))
        .and_then(|_| file.take(count).read_to_end(&mut body))
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let mut builder = builder
        .status(status)
        .header(header::CONTENT_LENGTH, body.len());
    if status == StatusCode::PARTIAL_CONTENT {
        let end = start + (body.len() as u64).max(1) - 1;
        builder = builder.header(
            header::CONTENT_RANGE,
            format!("bytes {start}-{end}/{length}"),
        );
    }
    builder
        .body(body)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

/// Parses `bytes=a-b` or `bytes=a-` into an inclusive range inside the file.
fn parse_range(value: &str, length: u64) -> Option<(u64, u64)> {
    let (start, end) = value.strip_prefix("bytes=")?.split_once('-')?;
    let start: u64 = start.parse().ok()?;
    let end = if end.is_empty() {
        length.checked_sub(1)?
    } else {
        end.parse::<u64>().ok()?.min(length.checked_sub(1)?)
    };
    (start <= end).then_some((start, end))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranges() {
        assert_eq!(parse_range("bytes=0-9", 100), Some((0, 9)));
        assert_eq!(parse_range("bytes=90-500", 100), Some((90, 99)));
        assert_eq!(parse_range("bytes=5-", 100), Some((5, 99)));
        for bad in ["bytes=100-", "bytes=9-3", "bytes=-5", "x", "bytes=a-b"] {
            assert_eq!(parse_range(bad, 100), None, "{bad}");
        }
        assert_eq!(parse_range("bytes=0-", 0), None);
    }
}
