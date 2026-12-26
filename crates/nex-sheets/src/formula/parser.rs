//! Formula text to expression tree.

use std::sync::Arc;

use super::refs;
use crate::address::Area;
use crate::value::{ErrorKind, Value};

#[derive(Debug, Clone, PartialEq)]
pub struct Reference {
    /// Sheet name; `None` for the formula's own sheet.
    pub sheet: Option<Arc<str>>,
    pub area: Area,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    Add,
    Sub,
    Mul,
    Div,
    Pow,
    Concat,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Value(Value),
    Ref(Reference),
    Name(Arc<str>),
    Negate(Box<Expr>),
    Percent(Box<Expr>),
    Binary(Op, Box<Expr>, Box<Expr>),
    /// Function name in upper case.
    Call(Arc<str>, Vec<Expr>),
    Array(Vec<Vec<Value>>),
    /// An omitted argument, as in `IF(A1,,2)`.
    Missing,
}

impl Expr {
    pub fn visit(&self, f: &mut impl FnMut(&Self)) {
        f(self);
        match self {
            Self::Negate(e) | Self::Percent(e) => e.visit(f),
            Self::Binary(_, a, b) => {
                a.visit(f);
                b.visit(f);
            }
            Self::Call(_, args) => args.iter().for_each(|a| a.visit(f)),
            _ => {}
        }
    }
}

enum Stop {
    /// The text is not a formula.
    Bad(String),
    /// A valid formula that uses something NexOffice does not calculate.
    Unsupported,
}

type Parsed<T> = Result<T, Stop>;

const MAX_DEPTH: usize = 128;

struct Parser<'a> {
    text: &'a str,
    at: usize,
    depth: usize,
}

/// `Ok(None)` means the formula is valid but cannot be calculated here.
pub fn parse(text: &str) -> Result<Option<Expr>, String> {
    if text.len() > 8192 {
        return Err("The formula is too long.".into());
    }
    let mut parser = Parser {
        text,
        at: 0,
        depth: 0,
    };
    let result = parser.expression(0).and_then(|e| {
        parser.space();
        if parser.at < text.len() {
            return Err(parser.bad());
        }
        Ok(e)
    });
    match result {
        Ok(expr) => Ok(Some(expr)),
        Err(Stop::Unsupported) => Ok(None),
        Err(Stop::Bad(message)) => Err(message),
    }
}

impl Parser<'_> {
    fn rest(&self) -> &str {
        &self.text[self.at..]
    }

    fn space(&mut self) {
        let rest = self.rest();
        self.at += rest.len() - rest.trim_start().len();
    }

    fn bad(&self) -> Stop {
        let near: String = self.rest().chars().take(12).collect();
        Stop::Bad(if near.is_empty() {
            "The formula is not complete.".into()
        } else {
            format!("The formula has a mistake near \"{near}\".")
        })
    }

    fn eat(&mut self, token: &str) -> bool {
        self.space();
        if self.rest().starts_with(token) {
            self.at += token.len();
            return true;
        }
        false
    }

    fn operator(&mut self) -> Option<(Op, u8, usize)> {
        self.space();
        let rest = self.rest();
        Some(match rest.as_bytes().first()? {
            b'=' => (Op::Eq, 1, 1),
            b'<' if rest.starts_with("<=") => (Op::Le, 1, 2),
            b'<' if rest.starts_with("<>") => (Op::Ne, 1, 2),
            b'<' => (Op::Lt, 1, 1),
            b'>' if rest.starts_with(">=") => (Op::Ge, 1, 2),
            b'>' => (Op::Gt, 1, 1),
            b'&' => (Op::Concat, 2, 1),
            b'+' => (Op::Add, 3, 1),
            b'-' => (Op::Sub, 3, 1),
            b'*' => (Op::Mul, 4, 1),
            b'/' => (Op::Div, 4, 1),
            b'^' => (Op::Pow, 5, 1),
            _ => return None,
        })
    }

    fn expression(&mut self, floor: u8) -> Parsed<Expr> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err(Stop::Bad("The formula is nested too deeply.".into()));
        }
        let mut left = self.unary()?;
        while let Some((op, level, length)) = self.operator() {
            if level <= floor {
                break;
            }
            self.at += length;
            let right = self.expression(level)?;
            left = Expr::Binary(op, Box::new(left), Box::new(right));
        }
        self.depth -= 1;
        Ok(left)
    }

    fn unary(&mut self) -> Parsed<Expr> {
        let mut negate = false;
        loop {
            if self.eat("-") {
                negate = !negate;
            } else if !self.eat("+") {
                break;
            }
        }
        // A minus sign binds tighter than `^`, as in Excel: -2^2 is 4.
        let mut value = self.primary()?;
        if negate {
            value = Expr::Negate(Box::new(value));
        }
        while self.eat("%") {
            value = Expr::Percent(Box::new(value));
        }
        if self.rest().starts_with('#') {
            return Err(Stop::Unsupported);
        }
        Ok(value)
    }

    fn primary(&mut self) -> Parsed<Expr> {
        self.space();
        let rest = self.rest();
        let Some(first) = rest.chars().next() else {
            return Err(self.bad());
        };
        match first {
            '(' => {
                self.at += 1;
                let inner = self.expression(0)?;
                self.space();
                if self.rest().starts_with(',') {
                    return Err(Stop::Unsupported);
                }
                if !self.eat(")") {
                    return Err(self.bad());
                }
                Ok(inner)
            }
            '"' => self.string().map(|s| Expr::Value(Value::text(s))),
            '{' => self.array(),
            '#' => {
                for kind in ErrorKind::ALL {
                    let name = kind.as_str();
                    if rest
                        .get(..name.len())
                        .is_some_and(|t| t.eq_ignore_ascii_case(name))
                    {
                        self.at += name.len();
                        return Ok(Expr::Value(Value::Error(kind)));
                    }
                }
                Err(self.bad())
            }
            '@' | '[' => Err(Stop::Unsupported),
            _ => self.word(first),
        }
    }

    fn string(&mut self) -> Parsed<String> {
        let mut out = String::new();
        self.at += 1;
        loop {
            let Some(end) = self.rest().find('"') else {
                return Err(Stop::Bad(
                    "A text in the formula has no closing quotation mark.".into(),
                ));
            };
            out.push_str(&self.rest()[..end]);
            self.at += end + 1;
            if !self.rest().starts_with('"') {
                return Ok(out);
            }
            out.push('"');
            self.at += 1;
        }
    }

    fn number(&mut self) -> Option<f64> {
        let bytes = self.rest().as_bytes();
        let digits = |from: usize| {
            bytes[from.min(bytes.len())..]
                .iter()
                .take_while(|b| b.is_ascii_digit())
                .count()
        };
        let mut length = digits(0);
        let mut any = length;
        if bytes.get(length) == Some(&b'.') {
            let more = digits(length + 1);
            any += more;
            length += 1 + more;
        }
        if any == 0 {
            return None;
        }
        if matches!(bytes.get(length), Some(b'e' | b'E')) {
            let sign = usize::from(matches!(bytes.get(length + 1), Some(b'+' | b'-')));
            let more = digits(length + 1 + sign);
            if more > 0 {
                length += 1 + sign + more;
            }
        }
        let value = self.rest()[..length].parse().ok()?;
        self.at += length;
        Some(value)
    }

    fn word(&mut self, first: char) -> Parsed<Expr> {
        if let Some((found, length)) = refs::read(self.rest()) {
            self.at += length;
            if self.rest().starts_with(':') {
                return Err(if self.rest().trim() == ":" {
                    self.bad()
                } else {
                    Stop::Unsupported
                });
            }
            return Ok(Expr::Ref(Reference {
                sheet: found.sheet.clone(),
                area: found.area(),
            }));
        }
        if first.is_ascii_digit() || first == '.' {
            return match self.number() {
                Some(n) => Ok(Expr::Value(Value::Number(n))),
                None => Err(self.bad()),
            };
        }
        // A reference whose cells were deleted keeps its sheet name.
        if let Some(at) = self.rest().find("!#REF!") {
            let sheet = &self.rest()[..at];
            let quoted = sheet.len() > 1
                && sheet.starts_with('\'')
                && sheet[1..].find('\'') == Some(sheet.len() - 2);
            if quoted
                || sheet
                    .chars()
                    .all(|c| c.is_alphanumeric() || c == '_' || c == '.')
            {
                self.at += at + "!#REF!".len();
                return Ok(Expr::Value(Value::Error(ErrorKind::Ref)));
            }
        }
        if first == '\'' {
            return Err(Stop::Unsupported);
        }
        if !(first.is_alphabetic() || matches!(first, '_' | '\\')) {
            return Err(self.bad());
        }
        let length: usize = self
            .rest()
            .chars()
            .take_while(|c| c.is_alphanumeric() || matches!(c, '_' | '.' | '\\' | '?'))
            .map(char::len_utf8)
            .sum();
        let word = self.rest()[..length].to_owned();
        self.at += length;
        let next = self.rest().chars().next();
        if next == Some('(') {
            self.at += 1;
            return self.call(&word);
        }
        if matches!(next, Some('[' | '!' | ':')) {
            return Err(Stop::Unsupported);
        }
        Ok(match word.to_ascii_uppercase().as_str() {
            "TRUE" => Expr::Value(Value::Bool(true)),
            "FALSE" => Expr::Value(Value::Bool(false)),
            _ => Expr::Name(word.into()),
        })
    }

    fn call(&mut self, word: &str) -> Parsed<Expr> {
        let upper = word.to_ascii_uppercase();
        let name = upper.strip_prefix("_XLFN.").unwrap_or(&upper);
        let name = name.strip_prefix("_XLWS.").unwrap_or(name);
        let mut args = Vec::new();
        if !self.eat(")") {
            loop {
                self.space();
                if self.rest().starts_with([',', ')']) {
                    args.push(Expr::Missing);
                } else {
                    args.push(self.expression(0)?);
                }
                if self.eat(")") {
                    break;
                }
                if !self.eat(",") {
                    return Err(self.bad());
                }
            }
        }
        let Some((min, max)) = super::functions::arity(name) else {
            // Known to Excel but not here: keep it. A typing mistake shows #NAME?.
            return if super::functions::is_known_elsewhere(name) || upper.starts_with("_XL") {
                Err(Stop::Unsupported)
            } else {
                Ok(Expr::Value(Value::Error(ErrorKind::Name)))
            };
        };
        if args.len() < min || args.len() > max {
            return Err(Stop::Bad(format!(
                "{name} has the wrong number of arguments."
            )));
        }
        Ok(Expr::Call(name.into(), args))
    }

    fn array(&mut self) -> Parsed<Expr> {
        self.at += 1;
        let mut rows = vec![Vec::new()];
        loop {
            self.space();
            let negative = self.eat("-");
            self.space();
            let value = match self.primary()? {
                Expr::Value(Value::Number(n)) if negative => Value::Number(-n),
                Expr::Value(v) if !negative => v,
                _ => return Err(self.bad()),
            };
            if let Some(row) = rows.last_mut() {
                row.push(value);
            }
            if self.eat("}") {
                break;
            }
            if self.eat(";") {
                rows.push(Vec::new());
            } else if !self.eat(",") {
                return Err(self.bad());
            }
        }
        let width = rows[0].len();
        if rows.iter().any(|r| r.len() != width) {
            return Err(self.bad());
        }
        Ok(Expr::Array(rows))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mistakes_and_unsupported_formulas_differ() {
        for bad in [
            "", "1+", "SUM(1", "(1", "\"a", "1 2", "SUM(1;2)", "ABS()", "{1,2;3}", "A1:",
        ] {
            assert!(parse(bad).is_err(), "{bad}");
        }
        for kept in [
            "Table1[Total]",
            "[1]Sheet1!A1",
            "LET(x,1,x)",
            "A1#",
            "@A1",
            "Jan:Dec!A1",
            "OFFSET(A1,1,1)",
        ] {
            assert_eq!(parse(kept), Ok(None), "{kept}");
        }
        for good in [
            "-2^2",
            "IF(A1,,2)",
            "'My Sheet'!A1:B2",
            "1.5e3%",
            "{1,-2;\"a\",TRUE}",
            "SUM(A:A, 1:1)",
            "Rate*2",
        ] {
            assert!(matches!(parse(good), Ok(Some(_))), "{good}");
        }
    }

    #[test]
    fn deep_nesting_is_an_error() {
        assert!(parse(&"(".repeat(5000)).is_err());
        assert!(parse(&"-".repeat(5000)).is_err());
    }
}
