//! Nex Writer document model with DOCX and plain-text adapters.

pub mod model;
mod props;
mod read;
mod styles;
mod template;
mod text;
mod write;

pub use model::{
    HeaderFooter, HfParagraph, ListLevel, Mark, Node, PageSetup, StyleInfo, WriterFile,
};
pub use read::read_docx;
pub use template::blank;
pub use text::{read_text, write_text};
pub use write::write_docx;
