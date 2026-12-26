use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::{Error, Package, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FileKind {
    Document,
    Spreadsheet,
    Presentation,
    Pdf,
}

impl FileKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Document => "document",
            Self::Spreadsheet => "spreadsheet",
            Self::Presentation => "presentation",
            Self::Pdf => "pdf",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FileFormat {
    Docx,
    Docm,
    Txt,
    Xlsx,
    Xlsm,
    Csv,
    Ods,
    Pptx,
    Pptm,
    Pdf,
}

/// Largest file NexOffice will read into memory.
pub const MAX_FILE_SIZE: u64 = 512 * 1024 * 1024;

impl FileFormat {
    pub fn from_path(path: &Path) -> Result<Self> {
        let extension = path
            .extension()
            .map(|e| e.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default();
        Ok(match extension.as_str() {
            "docx" | "dotx" => Self::Docx,
            "docm" => Self::Docm,
            "txt" => Self::Txt,
            "xlsx" | "xltx" => Self::Xlsx,
            "xlsm" => Self::Xlsm,
            "csv" => Self::Csv,
            "ods" => Self::Ods,
            "pptx" | "potx" => Self::Pptx,
            "pptm" => Self::Pptm,
            "pdf" => Self::Pdf,
            "doc" | "xls" | "ppt" => {
                return Err(Error::UnsupportedType(format!(
                    ".{extension} is the old binary Office format. Save it as .{extension}x first."
                )));
            }
            "" => return Err(Error::UnsupportedType("the file has no extension".into())),
            other => return Err(Error::UnsupportedType(format!(".{other}"))),
        })
    }

    pub fn kind(self) -> FileKind {
        match self {
            Self::Docx | Self::Docm | Self::Txt => FileKind::Document,
            Self::Xlsx | Self::Xlsm | Self::Csv | Self::Ods => FileKind::Spreadsheet,
            Self::Pptx | Self::Pptm => FileKind::Presentation,
            Self::Pdf => FileKind::Pdf,
        }
    }

    pub fn has_macros(self) -> bool {
        matches!(self, Self::Docm | Self::Xlsm | Self::Pptm)
    }

    fn label(self) -> &'static str {
        match self {
            Self::Docx | Self::Docm => "Word document",
            Self::Xlsx | Self::Xlsm => "Excel workbook",
            Self::Pptx | Self::Pptm => "PowerPoint presentation",
            Self::Ods => "OpenDocument spreadsheet",
            Self::Pdf => "PDF",
            Self::Txt | Self::Csv => "text",
        }
    }

    /// Checks that the content really is what the extension claims.
    pub fn validate(self, bytes: &[u8]) -> Result<()> {
        let mismatch = |detail: &str| Error::SignatureMismatch {
            expected: self.label(),
            detail: detail.into(),
        };
        match self {
            Self::Txt | Self::Csv => {
                let utf16 = bytes.starts_with(&[0xFF, 0xFE]) || bytes.starts_with(&[0xFE, 0xFF]);
                if !utf16 && bytes.iter().take(8192).any(|b| *b == 0) {
                    return Err(mismatch("It contains binary data."));
                }
                Ok(())
            }
            Self::Pdf => {
                let head = &bytes[..bytes.len().min(1024)];
                if head.windows(5).any(|w| w == b"%PDF-") {
                    Ok(())
                } else {
                    Err(mismatch("The PDF header is missing."))
                }
            }
            _ => {
                if bytes.starts_with(&[0xD0, 0xCF, 0x11, 0xE0]) {
                    return Err(mismatch(
                        "It is either password-protected or in the old binary Office format.",
                    ));
                }
                if !bytes.starts_with(b"PK") {
                    return Err(mismatch("It is not an Office package."));
                }
                let package = Package::open(bytes.to_vec())?;
                let marker = match self {
                    Self::Docx | Self::Docm => "wordprocessingml",
                    Self::Xlsx | Self::Xlsm => "spreadsheetml",
                    Self::Pptx | Self::Pptm => "presentationml",
                    _ => {
                        let kind = package.read_text("mimetype").unwrap_or_default();
                        return if kind.trim() == "application/vnd.oasis.opendocument.spreadsheet" {
                            Ok(())
                        } else {
                            Err(mismatch("It is another kind of document."))
                        };
                    }
                };
                let types = package.read_text("[Content_Types].xml")?;
                // Macro-enabled main parts use a vendor type instead of the standard one.
                let alternative = match self {
                    Self::Docm => "ms-word.document.macroEnabled",
                    Self::Xlsm => "ms-excel.sheet.macroEnabled",
                    Self::Pptm => "ms-powerpoint.presentation.macroEnabled",
                    _ => marker,
                };
                let main = main_content_type(&types);
                if main.contains(marker) || main.contains(alternative) {
                    Ok(())
                } else {
                    Err(mismatch("It is another kind of Office document."))
                }
            }
        }
    }
}

/// Finds the content type of the package's main part (`...main+xml`).
fn main_content_type(types: &str) -> &str {
    types
        .split("ContentType=\"")
        .skip(1)
        .filter_map(|rest| rest.split('"').next())
        .find(|t| t.ends_with("main+xml"))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_come_from_extensions() {
        assert_eq!(
            FileFormat::from_path(Path::new("C:/a/Report.DOCX")).unwrap(),
            FileFormat::Docx
        );
        assert!(FileFormat::from_path(Path::new("a.exe")).is_err());
        assert!(FileFormat::from_path(Path::new("noext")).is_err());
        let old = FileFormat::from_path(Path::new("a.doc")).unwrap_err();
        assert!(old.to_string().contains(".docx"));
    }

    #[test]
    fn signatures_must_match() {
        assert!(FileFormat::Pdf.validate(b"%PDF-1.7 ...").is_ok());
        assert!(FileFormat::Pdf.validate(b"PK\x03\x04").is_err());
        assert!(FileFormat::Docx.validate(b"MZ not a zip").is_err());
        assert!(FileFormat::Docx.validate(b"").is_err());
        assert!(FileFormat::Csv.validate(b"a,b\0c").is_err());
        let locked = FileFormat::Xlsx.validate(&[0xD0, 0xCF, 0x11, 0xE0, 0]);
        assert!(locked.unwrap_err().to_string().contains("password"));
    }
}
