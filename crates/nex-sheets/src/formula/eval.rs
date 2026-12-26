//! Calculates expression trees.

use std::sync::Arc;

use super::functions;
use super::parser::{Expr, Op};
use crate::address::Area;
use crate::value::{ErrorKind, Value};

/// What a formula can read. Implemented by the workbook.
pub trait Source {
    fn value(&self, sheet: usize, row: u32, col: u32) -> Value;
    /// Visits cells that exist, row by row.
    fn each(&self, sheet: usize, area: Area, visit: &mut dyn FnMut(u32, u32, &Value));
    /// Number of rows and columns in use.
    fn used(&self, sheet: usize) -> (u32, u32);
    fn sheet(&self, name: &str) -> Option<usize>;
    fn name(&self, name: &str, sheet: usize) -> Option<Arc<Expr>>;
    fn is_filtered_out(&self, sheet: usize, row: u32) -> bool;
    fn is_subtotal(&self, sheet: usize, row: u32, col: u32) -> bool;
    fn date1904(&self) -> bool;
    /// Local time as a serial date.
    fn now(&self) -> f64;
    fn random(&self) -> f64;
}

#[derive(Debug, Clone, PartialEq)]
pub struct Grid {
    pub cols: usize,
    pub cells: Vec<Value>,
}

impl Grid {
    pub fn rows(&self) -> usize {
        self.cells.len() / self.cols.max(1)
    }

    fn at(&self, row: usize, col: usize) -> Value {
        // Single rows, columns and values repeat, as in Excel.
        let row = if self.rows() == 1 { 0 } else { row };
        let col = if self.cols == 1 { 0 } else { col };
        if row >= self.rows() || col >= self.cols {
            return Value::Error(ErrorKind::Na);
        }
        self.cells[row * self.cols + col].clone()
    }
}

#[derive(Debug, Clone)]
pub enum Operand {
    Value(Value),
    Area(usize, Area),
    Grid(Grid),
}

pub struct Context<'a> {
    pub source: &'a dyn Source,
    pub sheet: usize,
    pub row: u32,
    pub col: u32,
    /// Ranges are calculated element by element instead of being reduced to one value.
    pub array: bool,
    pub depth: u8,
}

const MAX_NAME_DEPTH: u8 = 16;
const MAX_GRID: u64 = 2_000_000;

pub fn evaluate(expr: &Expr, context: &Context) -> Value {
    let value = context.scalar(context.eval(expr));
    // A formula that points to an empty cell shows zero.
    if value.is_empty() {
        Value::Number(0.0)
    } else {
        value
    }
}

impl Context<'_> {
    pub fn eval(&self, expr: &Expr) -> Operand {
        match expr {
            Expr::Value(v) => Operand::Value(v.clone()),
            Expr::Missing => Operand::Value(Value::Empty),
            Expr::Ref(r) => {
                let sheet = match &r.sheet {
                    None => Some(self.sheet),
                    Some(name) => self.source.sheet(name),
                };
                match sheet {
                    Some(sheet) => Operand::Area(sheet, r.area),
                    None => Operand::Value(Value::Error(ErrorKind::Ref)),
                }
            }
            Expr::Name(name) => {
                if self.depth >= MAX_NAME_DEPTH {
                    return Operand::Value(Value::Error(ErrorKind::Name));
                }
                match self.source.name(name, self.sheet) {
                    Some(inner) => Context {
                        depth: self.depth + 1,
                        ..*self
                    }
                    .eval(&inner),
                    None => Operand::Value(Value::Error(ErrorKind::Name)),
                }
            }
            Expr::Array(rows) => Operand::Grid(Grid {
                cols: rows[0].len(),
                cells: rows.iter().flatten().cloned().collect(),
            }),
            Expr::Negate(e) => self.map(&[self.eval(e)], &|v| {
                v[0].as_number()
                    .map_or_else(Value::Error, |n| Value::Number(-n))
            }),
            Expr::Percent(e) => self.map(&[self.eval(e)], &|v| {
                v[0].as_number()
                    .map_or_else(Value::Error, |n| Value::Number(n / 100.0))
            }),
            Expr::Binary(op, a, b) => self.map(&[self.eval(a), self.eval(b)], &|v| {
                binary(*op, &v[0], &v[1])
            }),
            Expr::Call(name, args) => functions::call(self, name, args),
        }
    }

    /// Applies a function of single values, element by element in array mode.
    pub fn map(&self, operands: &[Operand], f: &dyn Fn(&[Value]) -> Value) -> Operand {
        let single = |o: &Operand| match o {
            Operand::Value(_) => true,
            Operand::Area(_, a) => a.rows() == 1 && a.cols() == 1,
            Operand::Grid(g) => g.cells.len() == 1,
        };
        if !self.array || operands.iter().all(single) {
            let values: Vec<Value> = operands.iter().map(|o| self.scalar(o.clone())).collect();
            return Operand::Value(f(&values));
        }
        let mut grids = Vec::with_capacity(operands.len());
        for operand in operands {
            match self.grid(operand) {
                Ok(g) => grids.push(g),
                Err(e) => return Operand::Value(Value::Error(e)),
            }
        }
        let rows = grids.iter().map(Grid::rows).max().unwrap_or(1);
        let cols = grids.iter().map(|g| g.cols).max().unwrap_or(1);
        let mut cells = Vec::with_capacity(rows * cols);
        let mut values = Vec::with_capacity(grids.len());
        for r in 0..rows {
            for c in 0..cols {
                values.clear();
                values.extend(grids.iter().map(|g| g.at(r, c)));
                cells.push(f(&values));
            }
        }
        Operand::Grid(Grid { cols, cells })
    }

    /// Reduces to one value. A range gives the cell in the formula's own row or column.
    pub fn scalar(&self, operand: Operand) -> Value {
        match operand {
            Operand::Value(v) => v,
            Operand::Grid(g) => g.cells.first().cloned().unwrap_or_default(),
            Operand::Area(sheet, a) => {
                let (row, col) = if a.rows() == 1 && a.cols() == 1 {
                    (a.r1, a.c1)
                } else if a.cols() == 1 && (a.r1..=a.r2).contains(&self.row) {
                    (self.row, a.c1)
                } else if a.rows() == 1 && (a.c1..=a.c2).contains(&self.col) {
                    (a.r1, self.col)
                } else {
                    return Value::Error(ErrorKind::Value);
                };
                self.source.value(sheet, row, col)
            }
        }
    }

    pub fn value(&self, expr: &Expr) -> Value {
        self.scalar(self.eval(expr))
    }

    /// Limits whole rows and columns to the part that is in use.
    pub fn clip(&self, sheet: usize, area: Area) -> Area {
        let (rows, cols) = self.source.used(sheet);
        Area {
            r1: area.r1,
            c1: area.c1,
            r2: area.r2.min(rows.saturating_sub(1).max(area.r1)),
            c2: area.c2.min(cols.saturating_sub(1).max(area.c1)),
        }
    }

    pub fn grid(&self, operand: &Operand) -> Result<Grid, ErrorKind> {
        Ok(match operand {
            Operand::Value(v) => Grid {
                cols: 1,
                cells: vec![v.clone()],
            },
            Operand::Grid(g) => g.clone(),
            Operand::Area(sheet, area) => {
                let a = self.clip(*sheet, *area);
                if u64::from(a.rows()) * u64::from(a.cols()) > MAX_GRID {
                    return Err(ErrorKind::Num);
                }
                let cols = a.cols() as usize;
                let mut cells = vec![Value::Empty; a.rows() as usize * cols];
                self.source.each(*sheet, a, &mut |r, c, v| {
                    cells[(r - a.r1) as usize * cols + (c - a.c1) as usize] = v.clone();
                });
                Grid { cols, cells }
            }
        })
    }
}

fn binary(op: Op, a: &Value, b: &Value) -> Value {
    if let Value::Error(e) = a {
        return Value::Error(*e);
    }
    if let Value::Error(e) = b {
        return Value::Error(*e);
    }
    match op {
        Op::Concat => match (a.as_text(), b.as_text()) {
            (Ok(a), Ok(b)) => Value::text(format!("{a}{b}")),
            (Err(e), _) | (_, Err(e)) => Value::Error(e),
        },
        Op::Eq => Value::Bool(a.equals(b)),
        Op::Ne => Value::Bool(!a.equals(b)),
        Op::Lt => Value::Bool(a.compare(b).is_lt()),
        Op::Le => Value::Bool(a.compare(b).is_le()),
        Op::Gt => Value::Bool(a.compare(b).is_gt()),
        Op::Ge => Value::Bool(a.compare(b).is_ge()),
        _ => {
            let (a, b) = match (a.as_number(), b.as_number()) {
                (Ok(a), Ok(b)) => (a, b),
                (Err(e), _) | (_, Err(e)) => return Value::Error(e),
            };
            Value::number(match op {
                Op::Add => snap(a + b, a),
                Op::Sub => snap(a - b, a),
                Op::Mul => a * b,
                Op::Div if b == 0.0 => return Value::Error(ErrorKind::Div),
                Op::Div => a / b,
                _ if a == 0.0 && b == 0.0 => return Value::Error(ErrorKind::Num),
                _ if a == 0.0 && b < 0.0 => return Value::Error(ErrorKind::Div),
                _ => a.powf(b),
            })
        }
    }
}

/// Treats a tiny remainder of a subtraction as zero, so that `=0.3-0.2-0.1` shows 0.
fn snap(result: f64, operand: f64) -> f64 {
    if result != 0.0 && result.abs() < operand.abs() * 4e-16 {
        0.0
    } else {
        result
    }
}
