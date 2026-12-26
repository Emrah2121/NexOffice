//! Nex Slides scene model with a PPTX adapter.

mod draw;
pub mod model;
mod read;
mod table;
mod template;
mod text;
mod write;

pub use model::Deck;
pub use read::read_pptx;
pub use template::{blank, package as blank_package};
pub use write::write_pptx;
