//! Finds references in formula text and rewrites them, leaving everything else as typed.

use std::sync::Arc;

use crate::address::{Area, MAX_COLS, MAX_ROWS, Shift, column_name, parse_column};

/// One end of a reference. `None` for the missing part of `A:A` or `1:1`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct End {
    pub row: Option<(u32, bool)>,
    pub col: Option<(u32, bool)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RefText {
    /// Sheet name without quotes.
    pub sheet: Option<Arc<str>>,
    pub first: End,
    pub last: Option<End>,
}

impl RefText {
    pub fn area(&self) -> Area {
        let last = self.last.unwrap_or(self.first);
        let row = |e: End, default| e.row.map_or(default, |r| r.0);
        let col = |e: End, default| e.col.map_or(default, |c| c.0);
        Area::new(
            row(self.first, 0),
            col(self.first, 0),
            row(last, MAX_ROWS - 1),
            col(last, MAX_COLS - 1),
        )
    }
}

fn end_text(e: End, out: &mut String) {
    if let Some((col, fixed)) = e.col {
        if fixed {
            out.push('$');
        }
        out.push_str(&column_name(col));
    }
    if let Some((row, fixed)) = e.row {
        if fixed {
            out.push('$');
        }
        out.push_str(&(row + 1).to_string());
    }
}

pub fn quote_sheet(name: &str) -> String {
    let plain = name
        .chars()
        .all(|c| c.is_alphanumeric() || c == '_' || c == '.')
        && !name.starts_with(|c: char| c.is_ascii_digit() || c == '.')
        && crate::address::parse_cell(name).is_none()
        && !is_r1c1(name);
    if plain {
        name.to_owned()
    } else {
        format!("'{}'", name.replace('\'', "''"))
    }
}

fn is_r1c1(name: &str) -> bool {
    let upper = name.to_ascii_uppercase();
    matches!(upper.as_str(), "R" | "C" | "RC")
        || upper.strip_prefix('R').is_some_and(|rest| {
            rest.split('C')
                .all(|p| p.chars().all(|c| c.is_ascii_digit()))
                && rest.contains('C')
        })
}

impl std::fmt::Display for RefText {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut out = String::new();
        if let Some(sheet) = &self.sheet {
            out.push_str(&quote_sheet(sheet));
            out.push('!');
        }
        end_text(self.first, &mut out);
        if let Some(last) = self.last {
            out.push(':');
            end_text(last, &mut out);
        }
        f.write_str(&out)
    }
}

fn read_end(text: &str) -> Option<(End, usize)> {
    let bytes = text.as_bytes();
    let mut at = 0;
    let mut fixed = false;
    if bytes.first() == Some(&b'$') {
        fixed = true;
        at = 1;
    }
    let letters = bytes[at..]
        .iter()
        .take_while(|b| b.is_ascii_alphabetic())
        .count();
    let mut col = None;
    if letters > 0 {
        col = Some((parse_column(&text[at..at + letters])?, fixed));
        at += letters;
        fixed = false;
        if bytes.get(at) == Some(&b'$') {
            fixed = true;
            at += 1;
        }
    }
    let digits = bytes[at..]
        .iter()
        .take_while(|b| b.is_ascii_digit())
        .count();
    let mut row = None;
    if digits > 0 {
        let number: u32 = text[at..at + digits].parse().ok()?;
        if number == 0 || number > MAX_ROWS {
            return None;
        }
        row = Some((number - 1, fixed));
        at += digits;
    } else if fixed {
        return None;
    }
    (row.is_some() || col.is_some()).then_some((End { row, col }, at))
}

/// Reads a reference at the start of `text`. Returns it and its length.
pub fn read(text: &str) -> Option<(RefText, usize)> {
    let mut at = 0;
    let mut sheet = None;
    if text.starts_with('\'') {
        let mut name = String::new();
        let mut chars = text.char_indices().skip(1).peekable();
        loop {
            let (i, c) = chars.next()?;
            if c == '\'' {
                if chars.peek().is_some_and(|(_, n)| *n == '\'') {
                    chars.next();
                    name.push('\'');
                    continue;
                }
                at = i + 1;
                break;
            }
            name.push(c);
        }
        if !text[at..].starts_with('!') {
            return None;
        }
        at += 1;
        sheet = Some(name.into());
    } else {
        let length: usize = text
            .chars()
            .take_while(|c| c.is_alphanumeric() || matches!(c, '_' | '.'))
            .map(char::len_utf8)
            .sum();
        if length > 0 && text[length..].starts_with('!') {
            sheet = Some(text[..length].into());
            at = length + 1;
        }
    }
    let (first, length) = read_end(&text[at..])?;
    at += length;
    let mut last = None;
    if text[at..].starts_with(':')
        && let Some((end, length)) = read_end(&text[at + 1..])
        && end.row.is_some() == first.row.is_some()
        && end.col.is_some() == first.col.is_some()
    {
        last = Some(end);
        at += 1 + length;
    }
    if last.is_none() && (first.row.is_none() || first.col.is_none()) {
        return None;
    }
    // `LOG10(` is a function and `A1B` or `A1.x` a name.
    let next = text[at..].chars().next();
    if next.is_some_and(|c| c.is_alphanumeric() || matches!(c, '_' | '(' | '.' | '!' | '[')) {
        return None;
    }
    Some((RefText { sheet, first, last }, at))
}

/// Rewrites every reference in a formula. The callback returns the new text, or `None` to
/// leave the reference alone.
pub fn rewrite(text: &str, change: &mut dyn FnMut(&RefText) -> Option<String>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    let mut previous = ' ';
    while at < text.len() {
        let rest = &text[at..];
        let c = rest.chars().next().unwrap_or(' ');
        if c == '"' {
            let mut end = 1;
            loop {
                match rest[end..].find('"') {
                    None => {
                        end = rest.len();
                        break;
                    }
                    Some(i) if rest[end + i + 1..].starts_with('"') => end += i + 2,
                    Some(i) => {
                        end += i + 1;
                        break;
                    }
                }
            }
            out.push_str(&rest[..end]);
            at += end;
            previous = '"';
            continue;
        }
        if c == '[' {
            // Table columns and external files are not references of this workbook.
            let end = bracket_end(rest);
            out.push_str(&rest[..end]);
            at += end;
            previous = ']';
            continue;
        }
        let word = |c: char| c.is_alphanumeric() || matches!(c, '_' | '.' | '\\' | ']' | '$');
        if !word(previous) && (c.is_alphanumeric() || matches!(c, '$' | '\'' | '_')) {
            if let Some((found, length)) = read(rest) {
                match change(&found) {
                    Some(new) => out.push_str(&new),
                    None => out.push_str(&rest[..length]),
                }
                at += length;
                previous = 'A';
                continue;
            }
            if c == '\'' {
                let end = rest[1..].find('\'').map_or(rest.len(), |i| i + 2);
                out.push_str(&rest[..end]);
                at += end;
                previous = '\'';
                continue;
            }
        }
        out.push(c);
        previous = c;
        at += c.len_utf8();
    }
    out
}

fn bracket_end(text: &str) -> usize {
    let mut depth = 0;
    for (i, c) in text.char_indices() {
        match c {
            '[' => depth += 1,
            ']' => {
                depth -= 1;
                if depth == 0 {
                    return i + 1;
                }
            }
            _ => {}
        }
    }
    text.len()
}

/// Moves relative references, as when a formula is copied.
pub fn translate(text: &str, rows: i64, cols: i64) -> String {
    let step = |value: Option<(u32, bool)>, by: i64, limit: u32| -> Option<Option<(u32, bool)>> {
        let Some((v, fixed)) = value else {
            return Some(None);
        };
        if fixed {
            return Some(Some((v, fixed)));
        }
        let moved = i64::from(v) + by;
        (0..i64::from(limit))
            .contains(&moved)
            .then_some(Some((moved as u32, fixed)))
    };
    rewrite(text, &mut |r| {
        let end = |e: End| {
            Some(End {
                row: step(e.row, rows, MAX_ROWS)?,
                col: step(e.col, cols, MAX_COLS)?,
            })
        };
        let moved = end(r.first).and_then(|first| {
            let last = match r.last {
                Some(l) => Some(end(l)?),
                None => None,
            };
            Some(RefText {
                sheet: r.sheet.clone(),
                first,
                last,
            })
        });
        Some(moved.map_or_else(|| "#REF!".into(), |m| m.to_string()))
    })
}

/// Adjusts references after rows or columns were inserted or removed on `target`.
/// `own` is the sheet the formula is on.
pub fn shift(text: &str, own: &str, target: &str, shift: &Shift) -> String {
    rewrite(text, &mut |r| {
        let sheet = r.sheet.as_deref().unwrap_or(own);
        if !same_name(sheet, target) {
            return None;
        }
        let area = r.area();
        // `$` marks and the order of the ends stay as they were typed.
        let put = |e: End, row: u32, col: u32| End {
            row: e.row.map(|(_, f)| (row, f)),
            col: e.col.map(|(_, f)| (col, f)),
        };
        let Some(new) = shift.area(area) else {
            return Some(match &r.sheet {
                Some(s) => format!("{}!#REF!", quote_sheet(s)),
                None => "#REF!".into(),
            });
        };
        if new == area {
            return None;
        }
        let moved = RefText {
            sheet: r.sheet.clone(),
            first: put(r.first, new.r1, new.c1),
            last: r.last.map(|l| put(l, new.r2, new.c2)),
        };
        Some(moved.to_string())
    })
}

pub fn same_name(a: &str, b: &str) -> bool {
    a == b || a.to_lowercase() == b.to_lowercase()
}

pub fn rename_sheet(text: &str, old: &str, new: &str) -> String {
    rewrite(text, &mut |r| {
        let sheet = r.sheet.as_deref()?;
        same_name(sheet, old).then(|| {
            RefText {
                sheet: Some(new.into()),
                ..r.clone()
            }
            .to_string()
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copying_moves_only_relative_parts() {
        let t = |s: &str| translate(s, 2, 1);
        assert_eq!(t("A1+$A1+A$1+$A$1"), "B3+$A3+B$1+$A$1");
        assert_eq!(t("SUM(A1:B2)*LOG10(5)"), "SUM(B3:C4)*LOG10(5)");
        assert_eq!(t("A:A+1:1"), "B:B+3:3");
        assert_eq!(t("\"A1 \"\"B2\"\" \"&A1"), "\"A1 \"\"B2\"\" \"&B3");
        assert_eq!(t("'My Sheet'!A1+Data!B2"), "'My Sheet'!B3+Data!C4");
        assert_eq!(t("Table1[A1]+Rate1x+_A1"), "Table1[A1]+Rate1x+_A1");
        assert_eq!(translate("A1", -1, 0), "#REF!");
        assert_eq!(t("1.5E3+TRUE"), "1.5E3+TRUE");
    }

    #[test]
    fn structural_changes_adjust_references() {
        let insert = Shift {
            rows: true,
            at: 1,
            count: 2,
            insert: true,
        };
        assert_eq!(
            shift("SUM(A1:A3)+$B$5+Other!A3", "S", "S", &insert),
            "SUM(A1:A5)+$B$7+Other!A3"
        );
        assert_eq!(shift("s!A3", "Other", "S", &insert), "s!A5");
        let delete = Shift {
            rows: false,
            at: 1,
            count: 1,
            insert: false,
        };
        assert_eq!(
            shift("B1+C1+SUM(A1:C1)", "S", "S", &delete),
            "#REF!+B1+SUM(A1:B1)"
        );
        assert_eq!(shift("C:C", "S", "S", &delete), "B:B");
    }

    #[test]
    fn renaming_quotes_when_needed() {
        assert_eq!(
            rename_sheet("Old!A1+old!B:B+New!A1+\"Old!A1\"", "Old", "It's 2"),
            "'It''s 2'!A1+'It''s 2'!B:B+New!A1+\"Old!A1\""
        );
        assert_eq!(rename_sheet("'It''s 2'!A1", "It's 2", "Plain"), "Plain!A1");
        assert_eq!(quote_sheet("A1"), "'A1'");
        assert_eq!(quote_sheet("R1C1"), "'R1C1'");
    }
}
