//! Images held outside the document models and referred to by id.

use std::collections::HashMap;
use std::sync::Arc;

use crate::{Error, Result};

pub const MAX_IMAGE_SIZE: usize = 64 * 1024 * 1024;

#[derive(Debug, Clone)]
pub struct Media {
    pub bytes: Arc<[u8]>,
    pub mime: &'static str,
    pub extension: &'static str,
    /// Part name in the original package, when the image came from one.
    pub part: Option<String>,
}

#[derive(Debug, Default)]
pub struct MediaStore {
    items: HashMap<String, Media>,
    /// Ids by lower-case part name, for formats that look pictures up again when saving.
    parts: HashMap<String, String>,
    next: u32,
}

impl MediaStore {
    /// Stores an image after checking its signature. Identical images share one id.
    pub fn add(&mut self, bytes: Vec<u8>, part: Option<String>) -> Result<String> {
        if bytes.len() > MAX_IMAGE_SIZE {
            return Err(Error::TooLarge("the image is over 64 MB".into()));
        }
        let (mime, extension) = sniff_image(&bytes)
            .ok_or_else(|| Error::UnsupportedType("this image format cannot be used".into()))?;
        if let Some((id, existing)) = self.items.iter_mut().find(|(_, m)| *m.bytes == *bytes) {
            if existing.part.is_none() {
                existing.part = part;
            }
            return Ok(id.clone());
        }
        self.next += 1;
        let id = format!("m{}", self.next);
        self.items.insert(
            id.clone(),
            Media {
                bytes: bytes.into(),
                mime,
                extension,
                part,
            },
        );
        Ok(id)
    }

    pub fn get(&self, id: &str) -> Option<&Media> {
        self.items.get(id)
    }

    pub fn remember_parts(&mut self, parts: &HashMap<String, String>) {
        self.parts.clone_from(parts);
    }

    pub fn parts(&self) -> &HashMap<String, String> {
        &self.parts
    }

    pub fn total_bytes(&self) -> usize {
        self.items.values().map(|m| m.bytes.len()).sum()
    }
}

pub fn sniff_image(bytes: &[u8]) -> Option<(&'static str, &'static str)> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some(("image/png", "png"))
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some(("image/jpeg", "jpeg"))
    } else if bytes.starts_with(b"GIF8") {
        Some(("image/gif", "gif"))
    } else if bytes.starts_with(b"BM") && bytes.len() > 26 {
        Some(("image/bmp", "bmp"))
    } else {
        None
    }
}

/// Pixel dimensions, read from the image header.
pub fn image_size(bytes: &[u8]) -> Option<(u32, u32)> {
    let be32 = |at: usize| {
        bytes
            .get(at..at + 4)
            .map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    };
    let le16 = |at: usize| {
        bytes
            .get(at..at + 2)
            .map(|b| u32::from(u16::from_le_bytes([b[0], b[1]])))
    };
    let be16 = |at: usize| {
        bytes
            .get(at..at + 2)
            .map(|b| u32::from(u16::from_be_bytes([b[0], b[1]])))
    };
    match sniff_image(bytes)?.1 {
        "png" => Some((be32(16)?, be32(20)?)),
        "gif" => Some((le16(6)?, le16(8)?)),
        "bmp" => Some((le16(18)?, le16(22)?)),
        _ => {
            let mut at = 2;
            loop {
                if *bytes.get(at)? != 0xFF {
                    return None;
                }
                let marker = *bytes.get(at + 1)?;
                if marker == 0xFF {
                    at += 1;
                    continue;
                }
                let is_frame =
                    (0xC0..=0xCF).contains(&marker) && ![0xC4, 0xC8, 0xCC].contains(&marker);
                if is_frame {
                    return Some((be16(at + 7)?, be16(at + 5)?));
                }
                at += 2 + be16(at + 2)? as usize;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x05\0\0\0\x07\x08\x06\0\0\0";

    #[test]
    fn stores_and_deduplicates() {
        let mut store = MediaStore::default();
        let a = store.add(PNG.to_vec(), None).unwrap();
        let b = store.add(PNG.to_vec(), None).unwrap();
        assert_eq!(a, b);
        assert!(store.add(b"<svg onload=x>".to_vec(), None).is_err());
    }

    #[test]
    fn reads_sizes_and_survives_truncation() {
        assert_eq!(image_size(PNG), Some((5, 7)));
        for cut in 0..PNG.len() {
            let _ = image_size(&PNG[..cut]);
        }
        assert_eq!(image_size(&[0xFF, 0xD8, 0xFF, 0xE0]), None);
    }
}
