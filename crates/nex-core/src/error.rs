use std::path::{Path, PathBuf};

pub type Result<T, E = Error> = std::result::Result<T, E>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{action} failed for \"{}\": {source}", path.display())]
    Io {
        action: &'static str,
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("This file type is not supported: {0}")]
    UnsupportedType(String),
    #[error("The file does not contain valid {expected} data. {detail}")]
    SignatureMismatch {
        expected: &'static str,
        detail: String,
    },
    #[error("The file is damaged or is not a valid document: {0}")]
    Malformed(String),
    #[error("The file is too large to open safely: {0}")]
    TooLarge(String),
    #[error("{0}")]
    Invalid(String),
}

impl Error {
    pub fn io(action: &'static str, path: &Path, source: std::io::Error) -> Self {
        Self::Io {
            action,
            path: path.to_path_buf(),
            source,
        }
    }

    pub fn malformed(detail: impl Into<String>) -> Self {
        Self::Malformed(detail.into())
    }

    pub fn invalid(detail: impl Into<String>) -> Self {
        Self::Invalid(detail.into())
    }

    /// Stable machine-readable code for the user interface.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Io { source, .. } => match source.kind() {
                std::io::ErrorKind::NotFound => "not_found",
                std::io::ErrorKind::PermissionDenied => "permission_denied",
                _ => "io",
            },
            Self::UnsupportedType(_) => "unsupported_type",
            Self::SignatureMismatch { .. } => "signature_mismatch",
            Self::Malformed(_) => "malformed",
            Self::TooLarge(_) => "too_large",
            Self::Invalid(_) => "invalid",
        }
    }
}
