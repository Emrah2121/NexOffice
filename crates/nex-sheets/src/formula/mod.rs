//! Formulas: reading, rewriting and calculating.

pub mod eval;
mod functions;
pub mod parser;
pub mod refs;

use std::sync::Arc;

use crate::address::Area;
pub use parser::Expr;

/// A cell's formula. The text has no leading `=` and is always in English with `,` separators.
#[derive(Debug, PartialEq)]
pub struct Formula {
    pub text: String,
    /// `None` when NexOffice cannot calculate it. The value from the file is then kept.
    pub expr: Option<Expr>,
    /// Everything the formula reads directly.
    pub reads: Vec<Read>,
    pub volatile: bool,
    /// Attributes of array formulas and data tables, written back as they were.
    pub kept: Vec<(String, String)>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Read {
    Area(Option<Arc<str>>, Area),
    Name(Arc<str>),
}

impl Formula {
    /// Parses a formula. Text that is not a formula at all is an error; formulas that only
    /// use something unsupported are kept without an expression.
    pub fn parse(text: &str) -> Result<Self, String> {
        let parsed = parser::parse(text)?;
        let mut reads = Vec::new();
        let mut volatile = false;
        if let Some(expr) = &parsed {
            expr.visit(&mut |e| match e {
                Expr::Ref(r) => reads.push(Read::Area(r.sheet.clone(), r.area)),
                Expr::Name(n) => reads.push(Read::Name(n.clone())),
                Expr::Call(name, _) => volatile |= functions::is_volatile(name),
                _ => {}
            });
        }
        Ok(Self {
            text: text.to_owned(),
            expr: parsed,
            reads,
            volatile,
            kept: Vec::new(),
        })
    }

    /// A formula that is carried along but never calculated.
    pub fn keep(text: &str, kept: Vec<(String, String)>) -> Self {
        Self {
            text: text.to_owned(),
            expr: None,
            reads: Vec::new(),
            volatile: false,
            kept,
        }
    }

    pub fn is_calculated(&self) -> bool {
        self.expr.is_some()
    }
}

pub fn function_names() -> impl Iterator<Item = &'static str> {
    functions::NAMES.iter().copied()
}

pub(crate) fn eval_round(n: f64, digits: f64) -> f64 {
    functions::round_to(n, digits)
}
