//! The neutral document model shared with the editor.
//!
//! It mirrors DOCX: a flat list of paragraphs and tables. Sizes are in points, page
//! measurements in millimetres.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Node {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub attrs: Map<String, Value>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub content: Vec<Node>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub marks: Vec<Mark>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Mark {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub attrs: Map<String, Value>,
}

fn str_attr<'a>(attrs: &'a Map<String, Value>, name: &str) -> Option<&'a str> {
    attrs.get(name)?.as_str().filter(|s| !s.is_empty())
}

impl Node {
    pub fn new(kind: &str) -> Self {
        Self {
            kind: kind.into(),
            ..Self::default()
        }
    }

    pub fn text(text: impl Into<String>) -> Self {
        Self {
            kind: "text".into(),
            text: Some(text.into()),
            ..Self::default()
        }
    }

    pub fn set(&mut self, name: &str, value: impl Into<Value>) {
        let value = value.into();
        if !value.is_null() {
            self.attrs.insert(name.into(), value);
        }
    }

    #[must_use]
    pub fn with(mut self, name: &str, value: impl Into<Value>) -> Self {
        self.set(name, value);
        self
    }

    #[must_use]
    pub fn containing(mut self, content: Vec<Node>) -> Self {
        self.content = content;
        self
    }

    pub fn str(&self, name: &str) -> Option<&str> {
        str_attr(&self.attrs, name)
    }

    pub fn num(&self, name: &str) -> Option<f64> {
        self.attrs.get(name)?.as_f64()
    }

    pub fn flag(&self, name: &str) -> bool {
        self.attrs
            .get(name)
            .and_then(Value::as_bool)
            .unwrap_or(false)
    }

    pub fn mark(&self, kind: &str) -> Option<&Mark> {
        self.marks.iter().find(|m| m.kind == kind)
    }

    /// Text of this node and everything below it.
    pub fn plain_text(&self) -> String {
        match self.kind.as_str() {
            "text" => self.text.clone().unwrap_or_default(),
            "hard_break" => "\n".into(),
            _ => self.content.iter().map(Node::plain_text).collect(),
        }
    }

    /// Visits this node and all descendants.
    pub fn walk(&self, visit: &mut impl FnMut(&Node)) {
        visit(self);
        for child in &self.content {
            child.walk(visit);
        }
    }
}

impl Mark {
    pub fn new(kind: &str) -> Self {
        Self {
            kind: kind.into(),
            ..Self::default()
        }
    }

    #[must_use]
    pub fn with(mut self, name: &str, value: impl Into<Value>) -> Self {
        self.attrs.insert(name.into(), value.into());
        self
    }

    pub fn str(&self, name: &str) -> Option<&str> {
        str_attr(&self.attrs, name)
    }
}

/// Page size and margins in millimetres.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PageSetup {
    pub width: f64,
    pub height: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
    pub left: f64,
}

impl Default for PageSetup {
    fn default() -> Self {
        Self {
            width: 210.0,
            height: 297.0,
            top: 25.4,
            right: 25.4,
            bottom: 25.4,
            left: 25.4,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HfParagraph {
    /// May contain the tokens `{page}` and `{pages}`.
    pub text: String,
    #[serde(default)]
    pub align: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct HeaderFooter {
    pub paragraphs: Vec<HfParagraph>,
    /// The original has content beyond plain text. It is kept unless the user replaces it.
    pub complex: bool,
    /// Set by the editor when the user changed it.
    pub changed: bool,
}

/// A paragraph style with inheritance already resolved, for display.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct StyleInfo {
    pub id: String,
    pub name: String,
    pub font: Option<String>,
    pub size: Option<f64>,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub color: Option<String>,
    pub align: Option<String>,
    pub before: f64,
    pub after: f64,
    /// Line height as a multiple of single spacing.
    pub line: Option<f64>,
    pub indent: f64,
    pub indent_right: f64,
    pub first_line: f64,
    /// 0 for Heading 1, and so on.
    pub outline: Option<u8>,
    /// No space between neighbouring paragraphs of this style.
    pub contextual: bool,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ListLevel {
    /// `bullet`, `decimal`, `lowerLetter`, `upperLetter`, `lowerRoman`, `upperRoman` or `none`.
    pub format: String,
    /// For numbers, a pattern such as `%1.`; for bullets, the character.
    pub text: String,
    pub start: i64,
    pub indent: f64,
    pub hanging: f64,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct WriterFile {
    pub doc: Node,
    pub page: PageSetup,
    pub header: HeaderFooter,
    pub footer: HeaderFooter,
    pub styles: Vec<StyleInfo>,
    pub default_style: String,
    pub lists: BTreeMap<String, Vec<ListLevel>>,
    /// More than one section: page settings here describe the last one.
    pub sections: usize,
}
