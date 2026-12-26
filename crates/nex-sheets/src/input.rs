//! Turns what a person types into a value, the way spreadsheets do.

use crate::date;
use crate::value::{ErrorKind, Value};

/// A plain number inside text, as used when text is part of a calculation.
pub fn number_in_text(text: &str) -> Option<f64> {
    match parse(text.trim()) {
        (Value::Number(n), _) => Some(n),
        _ => None,
    }
}

fn plain_number(text: &str) -> Option<f64> {
    // Rust also accepts "inf", "nan" and a lone sign; cells do not.
    let ok = text.bytes().any(|b| b.is_ascii_digit())
        && text
            .bytes()
            .all(|b| b.is_ascii_digit() || matches!(b, b'.' | b'e' | b'E' | b'+' | b'-'));
    ok.then(|| text.parse().ok())
        .flatten()
        .filter(|n: &f64| n.is_finite())
}

/// `1,234,567.8`: groups of three after the first comma.
fn grouped_number(text: &str) -> Option<f64> {
    let (sign, digits) = match text.strip_prefix('-') {
        Some(rest) => (-1.0, rest),
        None => (1.0, text),
    };
    let (whole, fraction) = digits.split_once('.').unwrap_or((digits, ""));
    let mut groups = whole.split(',');
    let first = groups.next()?;
    let ok = !first.is_empty()
        && first.len() <= 3
        && first.bytes().all(|b| b.is_ascii_digit())
        && groups.all(|g| g.len() == 3 && g.bytes().all(|b| b.is_ascii_digit()))
        && fraction.bytes().all(|b| b.is_ascii_digit());
    if !ok {
        return None;
    }
    digits
        .replace(',', "")
        .parse::<f64>()
        .ok()
        // Hundreds of digits are kept as text.
        .filter(|n| n.is_finite())
        .map(|n| n * sign)
}

fn time(text: &str) -> Option<(f64, &'static str)> {
    let lower = text.trim().to_ascii_lowercase();
    let (body, half) = match (lower.strip_suffix("am"), lower.strip_suffix("pm")) {
        (Some(b), _) => (b.trim(), Some(0)),
        (_, Some(b)) => (b.trim(), Some(12)),
        _ => (lower.as_str(), None),
    };
    let parts: Vec<&str> = body.split(':').collect();
    if parts.len() > 3 || (parts.len() < 2 && half.is_none()) {
        return None;
    }
    let n = |i: usize| -> Option<u32> {
        parts.get(i).map_or(Some(0), |p| {
            (!p.is_empty() && p.len() <= 2 && p.bytes().all(|b| b.is_ascii_digit()))
                .then(|| p.parse().ok())?
        })
    };
    let (mut hour, minute, second) = (n(0)?, n(1)?, n(2)?);
    if let Some(offset) = half {
        if !(1..=12).contains(&hour) {
            return None;
        }
        hour = hour % 12 + offset;
    }
    if hour > 23 || minute > 59 || second > 59 {
        return None;
    }
    let format = match (half.is_some(), parts.len()) {
        (true, 3) => "h:mm:ss AM/PM",
        (true, _) => "h:mm AM/PM",
        (false, 3) => "h:mm:ss",
        _ => "h:mm",
    };
    Some((
        f64::from(hour * 3600 + minute * 60 + second) / 86_400.0,
        format,
    ))
}

const MONTHS: [&str; 12] = [
    "january",
    "february",
    "march",
    "april",
    "may",
    "june",
    "july",
    "august",
    "september",
    "october",
    "november",
    "december",
];

fn month_name(text: &str) -> Option<i64> {
    let lower = text.to_lowercase();
    MONTHS
        .iter()
        .position(|m| lower == *m || (lower.len() == 3 && m.starts_with(&lower)))
        .map(|i| i as i64 + 1)
}

/// Dates in the unambiguous forms `2026-12-31`, `31 Dec 2026` and `31.12.2026`, and `d/m/y`
/// or `m/d/y` when only one of the two is possible or the day comes first.
fn day(text: &str) -> Option<(f64, &'static str)> {
    let parts: Vec<&str> = text
        .split(['-', '/', '.', ' '])
        .filter(|p| !p.is_empty())
        .collect();
    let separators = text
        .chars()
        .filter(|c| matches!(c, '-' | '/' | '.' | ' '))
        .count();
    if parts.len() != 3 || separators != 2 {
        return None;
    }
    let n = |i: usize| -> Option<i64> {
        (parts[i].len() <= 4 && parts[i].bytes().all(|b| b.is_ascii_digit()))
            .then(|| parts[i].parse().ok())?
    };
    let year = |i: usize| -> Option<i64> {
        let y = n(i)?;
        match parts[i].len() {
            4 => Some(y),
            2 => Some(if y < 30 { 2000 + y } else { 1900 + y }),
            _ => None,
        }
    };
    let (y, m, d, format) = if parts[0].len() == 4 {
        (year(0)?, n(1)?, n(2)?, "yyyy-mm-dd")
    } else if let Some(m) = month_name(parts[1]) {
        (year(2)?, m, n(0)?, "d-mmm-yyyy")
    } else if let Some(m) = month_name(parts[0]) {
        (year(2)?, m, n(1)?, "d-mmm-yyyy")
    } else if text.contains(' ') {
        return None;
    } else {
        let (a, b) = (n(0)?, n(1)?);
        // Day first unless that is impossible.
        let (d, m) = if b > 12 { (b, a) } else { (a, b) };
        (year(2)?, m, d, "dd/mm/yyyy")
    };
    let valid = (1..=12).contains(&m)
        && (1900..=9999).contains(&y)
        && d >= 1
        && d <= i64::from(date::days_in_month(y, m as u32));
    valid.then(|| (date::serial(y, m, d), format))
}

/// The value of typed text and a number format that suits how it was typed.
pub fn parse(text: &str) -> (Value, Option<&'static str>) {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return (
            if text.is_empty() {
                Value::Empty
            } else {
                Value::text(text)
            },
            None,
        );
    }
    if let Some(n) = plain_number(trimmed) {
        return (Value::Number(n), None);
    }
    if let Some(rest) = trimmed.strip_suffix('%')
        && let Some(n) = plain_number(rest.trim()).or_else(|| grouped_number(rest.trim()))
    {
        // Dividing the decimal text avoids 0.07 becoming 0.07000000000000001.
        let n = format!("{n}e-2").parse().unwrap_or(n / 100.0);
        return (
            Value::Number(n),
            Some(if rest.contains('.') { "0.00%" } else { "0%" }),
        );
    }
    if trimmed.contains(',')
        && let Some(n) = grouped_number(trimmed)
    {
        return (
            Value::Number(n),
            Some(if trimmed.contains('.') {
                "#,##0.00"
            } else {
                "#,##0"
            }),
        );
    }
    for (symbol, whole, cents) in [
        ("$", "$#,##0", "$#,##0.00"),
        ("€", "€#,##0", "€#,##0.00"),
        ("£", "£#,##0", "£#,##0.00"),
    ] {
        let (sign, rest) = trimmed
            .strip_prefix('-')
            .map_or((1.0, trimmed), |r| (-1.0, r));
        if let Some(amount) = rest.strip_prefix(symbol)
            && let Some(n) = grouped_number(amount.trim())
        {
            return (
                Value::Number(n * sign),
                Some(if amount.contains('.') { cents } else { whole }),
            );
        }
    }
    if let Some((n, format)) = day(trimmed) {
        return (Value::Number(n), Some(format));
    }
    if let Some((n, format)) = time(trimmed) {
        return (Value::Number(n), Some(format));
    }
    if let Some((date_text, time_text)) = trimmed.split_once([' ', 'T'])
        && let (Some((d, _)), Some((t, _))) = (day(date_text), time(time_text))
    {
        return (Value::Number(d + t), Some("yyyy-mm-dd h:mm"));
    }
    match trimmed.to_ascii_uppercase().as_str() {
        "TRUE" => return (Value::Bool(true), None),
        "FALSE" => return (Value::Bool(false), None),
        _ => {}
    }
    if let Some(e) = ErrorKind::parse(trimmed) {
        return (Value::Error(e), None);
    }
    (Value::text(text), None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_text_becomes_the_obvious_value() {
        let number = |t: &str| match parse(t) {
            (Value::Number(n), f) => (n, f),
            other => panic!("{t}: {other:?}"),
        };
        assert_eq!(number("42"), (42.0, None));
        assert_eq!(number(" -1.5e3 "), (-1500.0, None));
        assert_eq!(number("7%"), (0.07, Some("0%")));
        assert_eq!(number("1,234.5"), (1234.5, Some("#,##0.00")));
        assert_eq!(number("-$5"), (-5.0, Some("$#,##0")));
        assert_eq!(number("2026-12-26").0, 46382.0);
        assert_eq!(number("26 Dec 2026").0, 46382.0);
        assert_eq!(number("26/12/2026").0, 46382.0);
        assert_eq!(number("12/26/2026").0, 46382.0);
        assert_eq!(number("12:00"), (0.5, Some("h:mm")));
        assert_eq!(number("12:30 am").0, 0.5 / 24.0);
        assert_eq!(number("2026-12-26 6:00").0, 46382.25);
        for text in [
            "1,23",
            "inf",
            "NaN",
            "-",
            "+",
            "e5",
            "1-2",
            "31/02/2026",
            "25:00",
            "1.2.3.4",
            "hello",
            "'5",
            "3 apples",
            "1 2 3",
        ] {
            assert!(
                matches!(parse(text).0, Value::Text(_)),
                "{text}: {:?}",
                parse(text)
            );
        }
        assert_eq!(parse("true").0, Value::Bool(true));
        assert_eq!(parse("").0, Value::Empty);
        assert_eq!(parse("#N/A").0, Value::Error(ErrorKind::Na));
    }
}
