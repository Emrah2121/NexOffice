use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKind {
    Null,
    Div,
    Value,
    Ref,
    Name,
    Num,
    Na,
}

impl ErrorKind {
    pub const ALL: [Self; 7] = [
        Self::Null,
        Self::Div,
        Self::Value,
        Self::Ref,
        Self::Name,
        Self::Num,
        Self::Na,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Null => "#NULL!",
            Self::Div => "#DIV/0!",
            Self::Value => "#VALUE!",
            Self::Ref => "#REF!",
            Self::Name => "#NAME?",
            Self::Num => "#NUM!",
            Self::Na => "#N/A",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|e| e.as_str().eq_ignore_ascii_case(text))
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub enum Value {
    #[default]
    Empty,
    Number(f64),
    Text(Arc<str>),
    Bool(bool),
    Error(ErrorKind),
}

impl Value {
    pub fn text(text: impl Into<Arc<str>>) -> Self {
        Self::Text(text.into())
    }

    /// A number, or the matching error if it is not finite.
    pub fn number(n: f64) -> Self {
        if n.is_finite() {
            Self::Number(n)
        } else {
            Self::Error(ErrorKind::Num)
        }
    }

    pub fn is_empty(&self) -> bool {
        matches!(self, Self::Empty)
    }

    pub fn as_number(&self) -> Result<f64, ErrorKind> {
        match self {
            Self::Empty => Ok(0.0),
            Self::Number(n) => Ok(*n),
            Self::Bool(b) => Ok(f64::from(u8::from(*b))),
            Self::Text(t) => crate::input::number_in_text(t).ok_or(ErrorKind::Value),
            Self::Error(e) => Err(*e),
        }
    }

    pub fn as_bool(&self) -> Result<bool, ErrorKind> {
        match self {
            Self::Empty => Ok(false),
            Self::Number(n) => Ok(*n != 0.0),
            Self::Bool(b) => Ok(*b),
            Self::Text(t) if t.eq_ignore_ascii_case("true") => Ok(true),
            Self::Text(t) if t.eq_ignore_ascii_case("false") => Ok(false),
            Self::Text(_) => Err(ErrorKind::Value),
            Self::Error(e) => Err(*e),
        }
    }

    pub fn as_text(&self) -> Result<Arc<str>, ErrorKind> {
        Ok(match self {
            Self::Empty => "".into(),
            Self::Number(n) => general(*n).into(),
            Self::Text(t) => t.clone(),
            Self::Bool(b) => if *b { "TRUE" } else { "FALSE" }.into(),
            Self::Error(e) => return Err(*e),
        })
    }

    /// The order Excel sorts in: numbers, text, booleans, errors.
    pub fn compare(&self, other: &Self) -> std::cmp::Ordering {
        let rank = |v: &Self| match v {
            Self::Number(_) | Self::Empty => 0,
            Self::Text(_) => 1,
            Self::Bool(_) => 2,
            Self::Error(_) => 3,
        };
        match (self, other) {
            (Self::Empty, Self::Text(t)) => "".cmp(t),
            (Self::Text(t), Self::Empty) => (**t).cmp(""),
            (Self::Text(a), Self::Text(b)) => fold(a).cmp(&fold(b)),
            (Self::Bool(a), Self::Bool(b)) => a.cmp(b),
            (Self::Empty, Self::Bool(b)) => false.cmp(b),
            (Self::Bool(b), Self::Empty) => b.cmp(&false),
            _ if rank(self) != rank(other) => rank(self).cmp(&rank(other)),
            _ => {
                let n = |v: &Self| v.as_number().unwrap_or(0.0);
                n(self).total_cmp(&n(other)).then_with(|| {
                    // total_cmp tells -0 from 0; cells do not.
                    std::cmp::Ordering::Equal
                })
            }
        }
    }

    pub fn equals(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Number(a), Self::Number(b)) => a == b,
            _ => self.compare(other).is_eq(),
        }
    }
}

pub fn fold(text: &str) -> String {
    text.to_lowercase()
}

/// A number as the General format shows it, with up to 15 significant digits.
pub fn general(n: f64) -> String {
    if n == 0.0 {
        return "0".into();
    }
    let abs = n.abs();
    if !(1e-9..1e15).contains(&abs) {
        let text = format!("{n:.14E}");
        let (mantissa, exponent) = text.split_once('E').unwrap_or((&text, "0"));
        let mantissa = mantissa.trim_end_matches('0').trim_end_matches('.');
        let exponent: i32 = exponent.parse().unwrap_or(0);
        let sign = if exponent < 0 { '-' } else { '+' };
        return format!("{mantissa}E{sign}{:02}", exponent.abs());
    }
    let digits = 14 - abs.log10().floor() as i32;
    let text = format!("{n:.*}", digits.clamp(0, 24) as usize);
    if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.').to_owned()
    } else {
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn general_hides_binary_noise() {
        for (n, text) in [
            (0.1 + 0.2, "0.3"),
            (1234567.0, "1234567"),
            (-2.5, "-2.5"),
            (1e20, "1E+20"),
            (1.5e-10, "1.5E-10"),
            (123456789012345.0, "123456789012345"),
            (1.0 / 3.0, "0.333333333333333"),
        ] {
            assert_eq!(general(n), text);
        }
    }

    #[test]
    fn order_is_numbers_text_booleans() {
        let sorted = [
            Value::Number(-1.0),
            Value::Number(5.0),
            Value::text("apple"),
            Value::text("Banana"),
            Value::Bool(false),
            Value::Error(ErrorKind::Na),
        ];
        assert!(sorted.windows(2).all(|w| w[0].compare(&w[1]).is_lt()));
        assert!(Value::Empty.equals(&Value::Number(0.0)));
        assert!(Value::Empty.equals(&Value::text("")));
        assert!(Value::text("A").equals(&Value::text("a")));
    }
}
