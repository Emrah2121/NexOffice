//! Delimited text.

use std::sync::Arc;

use nex_core::{Error, Result, fsx};

use crate::address::{MAX_COLS, MAX_ROWS};
use crate::sheet::Cell;
use crate::style::Style;
use crate::value::Value;
use crate::workbook::{Dirty, Loaded, TextFormat, Workbook};

pub fn parse(text: &str, separator: char) -> Vec<Vec<String>> {
    let mut rows = vec![vec![String::new()]];
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        let Some(field) = rows.last_mut().and_then(|r| r.last_mut()) else {
            break;
        };
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => {
                chars.next();
                field.push('"');
            }
            '"' if quoted => quoted = false,
            '"' if field.is_empty() => quoted = true,
            _ if quoted => field.push(c),
            '\r' if chars.peek() == Some(&'\n') => {}
            '\n' | '\r' => rows.push(vec![String::new()]),
            _ if c == separator => {
                if let Some(row) = rows.last_mut() {
                    row.push(String::new());
                }
            }
            _ => field.push(c),
        }
    }
    if rows.last().is_some_and(|r| r.len() == 1 && r[0].is_empty()) {
        rows.pop();
    }
    rows
}

/// Finds the separator that gives the first lines the most equal number of columns.
fn separator(text: &str) -> char {
    let sample: String = text.lines().take(20).collect::<Vec<_>>().join("\n");
    let mut best = (0, ',');
    // A comma may also be a decimal sign, so it only wins if it fits better.
    for candidate in [';', '\t', '|', ','] {
        let rows = parse(&sample, candidate);
        let columns = rows.first().map_or(0, Vec::len);
        let equal = rows.iter().filter(|r| r.len() == columns).count();
        let score = if columns < 2 {
            0
        } else {
            equal * 100 / rows.len() * 10 + columns.min(9)
        };
        if score > best.0 {
            best = (score, candidate);
        }
    }
    best.1
}

/// Turns `1.234,5` into `1234.5`.
fn from_decimal_comma(text: &str) -> Option<String> {
    let (whole, fraction) = text.split_once(',')?;
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let unsigned = whole.strip_prefix(['-', '+']).unwrap_or(whole);
    let mut groups = unsigned.split('.');
    let first = groups.next()?;
    let grouped = unsigned.contains('.');
    let fits = digits(first)
        && (!grouped || first.len() <= 3)
        && groups.all(|g| g.len() == 3 && digits(g))
        && digits(fraction);
    fits.then(|| format!("{}.{fraction}", whole.replace('.', "")))
}

/// Many countries write 1,5 for one and a half. Such files separate columns with something else.
fn has_decimal_comma(rows: &[Vec<String>], separator: char) -> bool {
    let fields = || rows.iter().flatten().map(|f| f.trim());
    separator != ','
        && fields().any(|f| from_decimal_comma(f).is_some())
        && !fields().any(|f| f.contains('.') && !f.contains(',') && f.parse::<f64>().is_ok())
}

pub fn read(bytes: &[u8]) -> Result<Loaded> {
    let text = fsx::decode_text(bytes);
    let separator = separator(&text);
    let rows = parse(&text, separator);
    let decimal_comma = has_decimal_comma(&rows, separator);
    if rows.len() > MAX_ROWS as usize || rows.iter().any(|r| r.len() > MAX_COLS as usize) {
        return Err(Error::TooLarge(
            "the text has more rows or columns than a sheet can hold".into(),
        ));
    }
    let mut book = Workbook::blank();
    book.text = TextFormat {
        separator,
        decimal_comma,
        mark: std::str::from_utf8(bytes).is_err() || bytes.starts_with(&[0xEF, 0xBB, 0xBF]),
    };
    let mut styles = std::collections::HashMap::new();
    let mut sheet = (*book.state.sheets[0]).clone();
    for (r, row) in rows.into_iter().enumerate() {
        let mut line = crate::sheet::Row::default();
        for (c, text) in row.into_iter().enumerate() {
            // Codes such as 007 or a long card number would be damaged as numbers.
            let digits = text.trim_start_matches('-');
            let is_code = digits.bytes().all(|b| b.is_ascii_digit())
                && (digits.len() > 15 || (digits.len() > 1 && digits.starts_with('0')));
            let (value, format) = if is_code {
                (
                    if text.is_empty() {
                        Value::Empty
                    } else {
                        Value::text(text)
                    },
                    None,
                )
            } else {
                let number = decimal_comma
                    .then(|| from_decimal_comma(text.trim()))
                    .flatten();
                match crate::input::parse(number.as_ref().unwrap_or(&text)) {
                    // Errors in text files are just text.
                    (Value::Error(_), _) => (Value::text(text), None),
                    other => other,
                }
            };
            let style = format.map_or(0, |f| {
                *styles.entry(f).or_insert_with(|| {
                    book.intern(Style {
                        format: f.into(),
                        ..Default::default()
                    })
                })
            });
            line.set(
                c as u32,
                Cell {
                    value,
                    style,
                    ..Cell::default()
                },
            );
        }
        if let Some((col, _)) = line.0.last() {
            sheet.width_used = sheet.width_used.max(col + 1);
            sheet.rows.insert(r as u32, Arc::new(line));
        }
    }
    book.state.sheets[0] = Arc::new(sheet);
    book.recalculate(&Dirty::All);
    Ok(Loaded {
        book,
        warnings: Vec::new(),
    })
}

/// Whether a style has nothing but a number format, which is part of the written text.
fn looks_plain(style: &Style) -> bool {
    *style
        == Style {
            format: Arc::clone(&style.format),
            base: style.base,
            ..Style::default()
        }
}

/// Writes one sheet as shown, except that numbers keep their full precision.
pub fn write(book: &Workbook, index: usize) -> (Vec<u8>, Vec<String>) {
    let sheet = &book.state.sheets[index];
    let (rows, cols) = sheet.used();
    let TextFormat {
        separator,
        decimal_comma,
        mark,
    } = book.text;
    let mut out = String::from(if mark { "\u{feff}" } else { "" });
    let mut plain = true;
    for r in 0..rows {
        for c in 0..cols {
            if c > 0 {
                out.push(separator);
            }
            let Some(cell) = sheet.cell(r, c) else {
                continue;
            };
            plain &= cell.formula.is_none() && looks_plain(book.style(cell.style));
            let text = match &cell.value {
                Value::Number(n) if !crate::numfmt::is_date(&book.style(cell.style).format) => {
                    let text = format!("{n}");
                    if decimal_comma {
                        text.replace('.', ",")
                    } else {
                        text
                    }
                }
                _ => book.shown(index, r, c),
            };
            if text.contains([separator, '"', '\n', '\r'])
                || text.starts_with(' ')
                || text.ends_with(' ')
            {
                out.push('"');
                out.push_str(&text.replace('"', "\"\""));
                out.push('"');
            } else {
                out.push_str(&text);
            }
        }
        out.push_str("\r\n");
    }
    let mut warnings = Vec::new();
    if !plain || !sheet.merges.is_empty() || !sheet.objects.is_empty() {
        warnings.push(
            "CSV keeps only values. Formulas, formatting and charts are not included.".to_owned(),
        );
    }
    if book.state.sheets.len() > 1 {
        warnings.push(format!(
            "{} other sheets were not saved to this file.",
            book.state.sheets.len() - 1
        ));
    }
    (out.into_bytes(), warnings)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quoting_and_separators() {
        assert_eq!(
            parse("a,\"b \"\"c\"\", d\"\r\n\"x\ny\",2\n", ','),
            [["a", "b \"c\", d"], ["x\ny", "2"]]
        );
        assert_eq!(separator("a;b;c\n1,5;2;3\n"), ';');
        assert_eq!(separator("a\tb\n1\t2\n"), '\t');
        assert_eq!(separator("just text"), ',');
        assert_eq!(
            parse("a,,b\n\nc", ','),
            [vec!["a", "", "b"], vec![""], vec!["c"]]
        );
    }

    #[test]
    fn decimal_commas_are_read_and_written_back() {
        let text = "\u{feff}ad;məbləğ\r\nÇinarə;1,5\r\nb;-1234,25\r\nc;2\r\n";
        let book = read(text.as_bytes()).unwrap().book;
        assert_eq!(book.cell(0, 1, 1).unwrap().value, Value::Number(1.5));
        assert_eq!(book.cell(0, 2, 1).unwrap().value, Value::Number(-1234.25));
        assert_eq!(String::from_utf8(write(&book, 0).0).unwrap(), text);
        let grouped = read(b"a;1.234,5\nb;1.2.3,4\n").unwrap().book;
        assert_eq!(grouped.cell(0, 0, 1).unwrap().value, Value::Number(1234.5));
        assert_eq!(grouped.cell(0, 1, 1).unwrap().value, Value::text("1.2.3,4"));
        // Numbers with points show that the comma means something else.
        let mixed = read(b"a;1.5\nb;1,5\n").unwrap().book;
        assert_eq!(mixed.cell(0, 1, 1).unwrap().value, Value::text("1,5"));
    }

    #[test]
    fn values_survive_and_codes_stay_text() {
        let loaded = read(b"name,code,amount,when\nA,007,\"1,234.50\",2026-01-02\n").unwrap();
        let book = &loaded.book;
        assert_eq!(book.cell(0, 1, 1).unwrap().value, Value::text("007"));
        assert_eq!(book.cell(0, 1, 2).unwrap().value, Value::Number(1234.5));
        assert_eq!(book.shown(0, 1, 3), "2026-01-02");
        let (bytes, warnings) = write(book, 0);
        assert!(warnings.is_empty());
        assert_eq!(
            String::from_utf8(bytes).unwrap(),
            "name,code,amount,when\r\nA,007,1234.5,2026-01-02\r\n"
        );
    }
}
