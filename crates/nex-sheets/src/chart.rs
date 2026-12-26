//! Charts and other things that float over the cells.

use std::sync::Arc;

use nex_core::xml::Element;
use serde::{Deserialize, Serialize};

use crate::address::Shift;
use crate::style::Color;

/// A position inside a cell. Offsets are in EMU.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Corner {
    pub row: u32,
    pub col: u32,
    pub dx: i64,
    pub dy: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ChartKind {
    Column,
    Bar,
    Line,
    Area,
    Pie,
    Scatter,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Series {
    /// Reference to the cell with the name, or the name itself.
    pub name_ref: Option<String>,
    pub name: String,
    pub categories: Option<String>,
    pub values: String,
    pub color: Option<Color>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Chart {
    pub kind: ChartKind,
    #[serde(default)]
    pub stacked: bool,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default = "yes")]
    pub legend: bool,
    pub series: Vec<Series>,
    /// The chart as it was in the file, while the user has not changed it.
    #[serde(skip)]
    pub original: Option<Arc<Element>>,
}

fn yes() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq)]
pub enum Body {
    Chart(Chart),
    /// Media id.
    Image(String),
    /// Something that is kept but not shown, such as a drawing.
    Other(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Object {
    pub id: u32,
    pub from: Corner,
    pub to: Corner,
    pub body: Body,
    /// The anchor element from the file.
    pub anchor: Option<Arc<Element>>,
    /// Chart part in the original package.
    pub part: Option<Arc<str>>,
    /// The user moved or resized it, so the anchor needs both corners.
    pub placed: bool,
}

impl Object {
    pub fn shift(&mut self, shift: &Shift) {
        // An object whose cells are removed stays, at the place where they were.
        let line = |i: u32| shift.index(i).unwrap_or(shift.at);
        if shift.rows {
            self.from.row = line(self.from.row);
            self.to.row = line(self.to.row).max(self.from.row);
        } else {
            self.from.col = line(self.from.col);
            self.to.col = line(self.to.col).max(self.from.col);
        }
    }
}

impl Chart {
    /// Applies a change to every reference, in the model and in the kept original.
    pub fn rewrite(&mut self, f: &dyn Fn(&str) -> String) {
        for s in &mut self.series {
            s.values = f(&s.values);
            for text in [&mut s.name_ref, &mut s.categories].into_iter().flatten() {
                *text = f(text);
            }
        }
        if let Some(original) = &mut self.original {
            rewrite_formulas(Arc::make_mut(original), "c:f", f);
        }
    }
}

/// Rewrites the text of every element called `name`.
pub fn rewrite_formulas(element: &mut Element, name: &str, f: &dyn Fn(&str) -> String) {
    if element.name == name {
        let text = element.text_content();
        let new = f(&text);
        if new != text {
            element.children = vec![nex_core::xml::Node::Text(new)];
        }
        return;
    }
    for child in &mut element.children {
        if let nex_core::xml::Node::Element(e) = child {
            rewrite_formulas(e, name, f);
        }
    }
}
