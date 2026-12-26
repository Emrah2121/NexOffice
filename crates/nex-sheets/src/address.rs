//! Cell addresses. Rows and columns count from zero.

use serde::{Deserialize, Serialize};

pub const MAX_ROWS: u32 = 1_048_576;
pub const MAX_COLS: u32 = 16_384;

pub fn column_name(mut col: u32) -> String {
    let mut out = Vec::new();
    loop {
        out.push(b'A' + (col % 26) as u8);
        if col < 26 {
            break;
        }
        col = col / 26 - 1;
    }
    out.iter().rev().map(|b| *b as char).collect()
}

pub fn parse_column(text: &str) -> Option<u32> {
    if text.is_empty() || text.len() > 3 {
        return None;
    }
    let mut col = 0u32;
    for b in text.bytes() {
        if !b.is_ascii_alphabetic() {
            return None;
        }
        col = col * 26 + u32::from(b.to_ascii_uppercase() - b'A') + 1;
    }
    (col <= MAX_COLS).then(|| col - 1)
}

pub fn cell_name(row: u32, col: u32) -> String {
    format!("{}{}", column_name(col), row + 1)
}

/// Parses `B7`, ignoring `$`.
pub fn parse_cell(text: &str) -> Option<(u32, u32)> {
    let text = text.replace('$', "");
    let split = text.find(|c: char| c.is_ascii_digit())?;
    let col = parse_column(&text[..split])?;
    let row: u32 = text[split..].parse().ok()?;
    (1..=MAX_ROWS).contains(&row).then(|| (row - 1, col))
}

/// A rectangle of cells, both ends included.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Area {
    pub r1: u32,
    pub c1: u32,
    pub r2: u32,
    pub c2: u32,
}

impl Area {
    pub fn new(r1: u32, c1: u32, r2: u32, c2: u32) -> Self {
        Self {
            r1: r1.min(r2),
            c1: c1.min(c2),
            r2: r1.max(r2),
            c2: c1.max(c2),
        }
    }

    pub fn cell(row: u32, col: u32) -> Self {
        Self::new(row, col, row, col)
    }

    pub fn contains(&self, row: u32, col: u32) -> bool {
        (self.r1..=self.r2).contains(&row) && (self.c1..=self.c2).contains(&col)
    }

    pub fn intersect(&self, other: &Self) -> Option<Self> {
        let (r1, r2) = (self.r1.max(other.r1), self.r2.min(other.r2));
        let (c1, c2) = (self.c1.max(other.c1), self.c2.min(other.c2));
        (r1 <= r2 && c1 <= c2).then_some(Self { r1, c1, r2, c2 })
    }

    pub fn encloses(&self, other: &Self) -> bool {
        self.contains(other.r1, other.c1) && self.contains(other.r2, other.c2)
    }

    pub fn rows(&self) -> u32 {
        self.r2 - self.r1 + 1
    }

    pub fn cols(&self) -> u32 {
        self.c2 - self.c1 + 1
    }

    pub fn is_valid(&self) -> bool {
        self.r1 <= self.r2 && self.c1 <= self.c2 && self.r2 < MAX_ROWS && self.c2 < MAX_COLS
    }

    /// `A1`, `A1:B2`, `A:C` or `1:3`, ignoring `$`.
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.replace('$', "");
        let Some((a, b)) = text.split_once(':') else {
            let (r, c) = parse_cell(&text)?;
            return Some(Self::cell(r, c));
        };
        if let (Some((r1, c1)), Some((r2, c2))) = (parse_cell(a), parse_cell(b)) {
            return Some(Self::new(r1, c1, r2, c2));
        }
        if let (Some(c1), Some(c2)) = (parse_column(a), parse_column(b)) {
            return Some(Self::new(0, c1, MAX_ROWS - 1, c2));
        }
        let (r1, r2): (u32, u32) = (a.parse().ok()?, b.parse().ok()?);
        (r1 >= 1 && r2 >= 1 && r1.max(r2) <= MAX_ROWS)
            .then(|| Self::new(r1 - 1, 0, r2 - 1, MAX_COLS - 1))
    }
}

impl std::fmt::Display for Area {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", cell_name(self.r1, self.c1))?;
        if self.r1 != self.r2 || self.c1 != self.c2 {
            write!(f, ":{}", cell_name(self.r2, self.c2))?;
        }
        Ok(())
    }
}

/// Rows or columns inserted into or removed from a sheet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shift {
    pub rows: bool,
    pub at: u32,
    pub count: u32,
    pub insert: bool,
}

impl Shift {
    fn limit(&self) -> u32 {
        if self.rows { MAX_ROWS } else { MAX_COLS }
    }

    /// The new index of a row or column, or `None` if it is gone.
    pub fn index(&self, i: u32) -> Option<u32> {
        if i < self.at {
            Some(i)
        } else if self.insert {
            Some(i + self.count).filter(|n| *n < self.limit())
        } else if i < self.at + self.count {
            None
        } else {
            Some(i - self.count)
        }
    }

    /// Moves a span. It grows when lines are inserted inside and shrinks when some are removed.
    pub fn span(&self, first: u32, last: u32) -> Option<(u32, u32)> {
        let end = self.limit() - 1;
        if first == 0 && last == end {
            return Some((first, last));
        }
        if self.insert {
            let first = self.index(first)?;
            return Some((first, self.index(last).unwrap_or(end)));
        }
        let gone = self.at..self.at + self.count;
        let start = if gone.contains(&first) {
            self.at
        } else {
            self.index(first)?
        };
        let stop = if gone.contains(&last) {
            self.at.checked_sub(1)?
        } else {
            self.index(last)?
        };
        (start <= stop).then_some((start, stop))
    }

    pub fn area(&self, a: Area) -> Option<Area> {
        if self.rows {
            let (r1, r2) = self.span(a.r1, a.r2)?;
            Some(Area { r1, r2, ..a })
        } else {
            let (c1, c2) = self.span(a.c1, a.c2)?;
            Some(Area { c1, c2, ..a })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_round_trip() {
        for (col, name) in [
            (0, "A"),
            (25, "Z"),
            (26, "AA"),
            (701, "ZZ"),
            (702, "AAA"),
            (16383, "XFD"),
        ] {
            assert_eq!(column_name(col), name);
            assert_eq!(parse_column(name), Some(col));
        }
        assert_eq!(parse_column("XFE"), None);
        assert_eq!(parse_cell("$B$7"), Some((6, 1)));
        assert_eq!(parse_cell("A0"), None);
        assert_eq!(parse_cell("A1048577"), None);
        assert_eq!(Area::parse("C3:A1"), Some(Area::new(0, 0, 2, 2)));
        assert_eq!(
            Area::parse("B:C").map(|a| (a.r2, a.c1)),
            Some((MAX_ROWS - 1, 1))
        );
    }

    #[test]
    fn shifts_move_grow_and_remove() {
        let insert = Shift {
            rows: true,
            at: 2,
            count: 3,
            insert: true,
        };
        assert_eq!(
            insert.area(Area::new(1, 0, 4, 0)),
            Some(Area::new(1, 0, 7, 0))
        );
        assert_eq!(
            insert.area(Area::new(2, 0, 4, 0)),
            Some(Area::new(5, 0, 7, 0))
        );
        let delete = Shift {
            rows: true,
            at: 2,
            count: 3,
            insert: false,
        };
        assert_eq!(delete.area(Area::new(2, 0, 4, 0)), None);
        assert_eq!(
            delete.area(Area::new(1, 0, 3, 0)),
            Some(Area::new(1, 0, 1, 0))
        );
        assert_eq!(
            delete.area(Area::new(3, 0, 6, 0)),
            Some(Area::new(2, 0, 3, 0))
        );
        assert_eq!(
            delete.area(Area::new(0, 0, 0, 0)),
            Some(Area::new(0, 0, 0, 0))
        );
    }
}
