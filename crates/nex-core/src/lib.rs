//! Shared foundations for the NexOffice document engines.

pub mod error;
pub mod filetype;
pub mod fsx;
pub mod media;
pub mod opc;
pub mod units;
pub mod xml;

pub use error::{Error, Result};
pub use filetype::{FileFormat, FileKind};
pub use media::{Media, MediaStore};
pub use opc::Package;
