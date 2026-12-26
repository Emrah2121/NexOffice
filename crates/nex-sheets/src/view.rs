//! What the interface asks for. It never holds more than the visible cells.

use serde::Serialize;

use crate::address::{Area, MAX_COLS, MAX_ROWS};
use crate::chart::{Body, Chart, Corner};
use crate::numfmt;
use crate::style::Style;
use crate::value::{Value, general};
use crate::workbook::Workbook;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BookInfo {
    pub sheets: Vec<SheetInfo>,
    pub active: usize,
    pub can_undo: Option<String>,
    pub can_redo: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SheetInfo {
    pub name: String,
    pub hidden: bool,
    /// Cannot be shown at all.
    pub foreign: bool,
    pub used: (u32, u32),
    pub default_width: f64,
    pub default_height: f64,
    /// `[first, last, width, hidden]`
    pub cols: Vec<(u32, u32, Option<f64>, bool)>,
    /// `[first, last, height, hidden]`
    pub rows: Vec<(u32, u32, Option<f64>, bool)>,
    pub merges: Vec<Area>,
    pub freeze: (u32, u32),
    pub filter: Option<FilterInfo>,
    pub grid_lines: bool,
    pub page: crate::sheet::PageSetup,
    pub objects: Vec<ObjectInfo>,
}

#[derive(Debug, Serialize)]
pub struct FilterInfo {
    pub area: Area,
    /// Columns with a condition.
    pub active: Vec<u32>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ObjectInfo {
    pub id: u32,
    pub from: Corner,
    pub to: Corner,
    pub chart: Option<Chart>,
    pub image: Option<String>,
    pub label: Option<String>,
    /// A chart from a file, whose formatting is lost when its settings change.
    pub imported: bool,
}

#[derive(Debug, Serialize)]
pub struct CellView {
    pub r: u32,
    pub c: u32,
    pub t: String,
    pub s: u32,
    /// Default alignment: `l`, `r` or `c`.
    pub a: char,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub k: Option<&'static str>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Window {
    pub cells: Vec<CellView>,
    /// Styles of whole columns and rows that matter for empty cells.
    pub col_styles: Vec<(u32, u32, u32)>,
    pub row_styles: Vec<(u32, u32)>,
    /// Styles from index `styles_from` on.
    pub styles: Vec<Style>,
    pub styles_from: usize,
}

#[derive(Debug, Serialize)]
pub struct CellDetail {
    /// Text for the formula bar.
    pub input: String,
    pub style: Style,
    /// The formula cannot be calculated here; its last value is shown.
    pub kept: bool,
}

#[derive(Debug, Default, Serialize)]
pub struct Stats {
    pub filled: usize,
    pub numbers: usize,
    pub sum: f64,
    pub min: f64,
    pub max: f64,
}

#[derive(Debug, Serialize)]
pub struct SeriesData {
    pub name: String,
    pub categories: Vec<String>,
    /// Category values for scatter charts.
    pub x: Vec<Option<f64>>,
    pub values: Vec<Option<f64>>,
}

/// Longest text sent for display. The formula bar gets all of it.
const SHOWN: usize = 1000;

impl Workbook {
    pub fn info(&self) -> BookInfo {
        let sheets = self
            .state
            .sheets
            .iter()
            .map(|s| {
                let mut rows: Vec<(u32, u32, Option<f64>, bool)> = Vec::new();
                let mut push = |r: u32, height: Option<f64>, hidden: bool| match rows.last_mut() {
                    Some(last) if last.1 + 1 == r && last.2 == height && last.3 == hidden => {
                        last.1 = r
                    }
                    _ => rows.push((r, r, height, hidden)),
                };
                let mut filtered = s.filtered.iter().copied().peekable();
                for (r, info) in &s.row_info {
                    while let Some(f) = filtered.next_if(|f| f < r) {
                        push(f, None, true);
                    }
                    let out = filtered.next_if(|f| f == r).is_some();
                    if info.height.is_some() || info.hidden || out {
                        push(*r, info.height, info.hidden || out);
                    }
                }
                filtered.for_each(|f| push(f, None, true));
                SheetInfo {
                    name: s.name.to_string(),
                    hidden: !s.is_visible(),
                    foreign: s.foreign,
                    used: s.used(),
                    default_width: s.default_width,
                    default_height: s.default_height,
                    cols: s
                        .cols
                        .iter()
                        .filter(|c| c.width.is_some() || c.hidden)
                        .map(|c| (c.first, c.last, c.width, c.hidden))
                        .collect(),
                    rows,
                    merges: (*s.merges).clone(),
                    freeze: s.freeze,
                    filter: s.filter.as_ref().map(|f| FilterInfo {
                        area: f.area,
                        active: f
                            .columns
                            .iter()
                            .map(|c| f.area.c1 + c.0)
                            .chain(f.kept.iter().filter_map(|e| {
                                Some(f.area.c1 + e.attr("colId")?.parse::<u32>().ok()?)
                            }))
                            .collect(),
                    }),
                    grid_lines: s.grid_lines,
                    page: s.page(),
                    objects: s
                        .objects
                        .iter()
                        .map(|o| {
                            let (mut chart, mut image, mut label, mut imported) =
                                (None, None, None, false);
                            match &o.body {
                                Body::Chart(c) => {
                                    imported = c.original.is_some();
                                    chart = Some(c.clone());
                                }
                                Body::Image(id) => image = Some(id.clone()),
                                Body::Other(text) => label = Some(text.clone()),
                            }
                            ObjectInfo {
                                id: o.id,
                                from: o.from,
                                to: o.to,
                                chart,
                                image,
                                label,
                                imported,
                            }
                        })
                        .collect(),
                }
            })
            .collect();
        BookInfo {
            sheets,
            active: self.state.active,
            can_undo: self.undo.last().map(|u| u.0.clone()),
            can_redo: self.redo.last().map(|u| u.0.clone()),
        }
    }

    /// The cells of an area. `known` is how many styles the interface already has.
    pub fn window(&self, sheet: usize, area: Area, known: usize) -> Option<Window> {
        let s = self.state.sheets.get(sheet)?;
        let mut cells = Vec::new();
        s.each(area, |r, c, cell| {
            let shown = numfmt::format(&cell.value, &self.style(cell.style).format, self.date1904);
            let mut text = shown.text;
            if let Some((cut, _)) = text.char_indices().nth(SHOWN) {
                text.truncate(cut);
            }
            let a = match cell.value {
                Value::Number(_) => 'r',
                Value::Bool(_) | Value::Error(_) => 'c',
                _ => 'l',
            };
            cells.push(CellView {
                r,
                c,
                t: text,
                s: cell.style,
                a,
                k: shown.color,
            });
        });
        let known = known.min(self.styles.len());
        Some(Window {
            cells,
            col_styles: s
                .cols
                .iter()
                .filter(|c| c.last >= area.c1 && c.first <= area.c2)
                .filter_map(|c| Some((c.first, c.last, c.style?)))
                .collect(),
            row_styles: s
                .row_info
                .range(area.r1..=area.r2)
                .filter_map(|(r, i)| Some((*r, i.style?)))
                .collect(),
            styles: self.styles[known..].to_vec(),
            styles_from: known,
        })
    }

    pub fn shown(&self, sheet: usize, row: u32, col: u32) -> String {
        self.cell(sheet, row, col).map_or_else(String::new, |c| {
            numfmt::format(&c.value, &self.style(c.style).format, self.date1904).text
        })
    }

    /// What the formula bar shows, and what typing it back would restore.
    pub fn input_text(&self, sheet: usize, row: u32, col: u32) -> String {
        let Some(cell) = self.cell(sheet, row, col) else {
            return String::new();
        };
        if let Some(formula) = &cell.formula {
            return format!("={}", crate::xlsx::strip_prefixes(&formula.text));
        }
        let format = &self.style(cell.style).format;
        match &cell.value {
            Value::Empty => String::new(),
            Value::Number(n) => {
                if numfmt::is_date(format) {
                    let code = match (n.trunc() != 0.0, n.fract() != 0.0) {
                        (true, true) => "yyyy-mm-dd h:mm:ss",
                        (true, false) => "yyyy-mm-dd",
                        _ => "h:mm:ss",
                    };
                    return numfmt::format(&cell.value, code, self.date1904).text;
                }
                if format.ends_with('%') {
                    return format!("{}%", general(n * 100.0));
                }
                // The shortest text that reads back as the same number.
                format!("{n}")
            }
            Value::Text(t) => {
                let ambiguous = &**format != "@"
                    && (t.starts_with(['=', '\''])
                        || !matches!(crate::input::parse(t).0, Value::Text(_)));
                if ambiguous {
                    format!("'{t}")
                } else {
                    t.to_string()
                }
            }
            Value::Bool(_) | Value::Error(_) => self.shown(sheet, row, col),
        }
    }

    pub fn detail(&self, sheet: usize, row: u32, col: u32) -> Option<CellDetail> {
        let s = self.state.sheets.get(sheet)?;
        Some(CellDetail {
            input: self.input_text(sheet, row, col),
            style: self.style(s.style_at(row, col)).clone(),
            kept: s
                .cell(row, col)
                .and_then(|c| c.formula.as_ref())
                .is_some_and(|f| !f.is_calculated()),
        })
    }

    pub fn stats(&self, sheet: usize, areas: &[Area]) -> Stats {
        let mut stats = Stats::default();
        let Some(s) = self.state.sheets.get(sheet) else {
            return stats;
        };
        for (i, area) in areas.iter().enumerate() {
            s.each(*area, |r, c, cell| {
                if cell.value.is_empty() || areas[..i].iter().any(|a| a.contains(r, c)) {
                    return;
                }
                stats.filled += 1;
                if let Value::Number(n) = cell.value {
                    (stats.min, stats.max) = if stats.numbers == 0 {
                        (n, n)
                    } else {
                        (stats.min.min(n), stats.max.max(n))
                    };
                    stats.numbers += 1;
                    stats.sum += n;
                }
            });
        }
        stats.sum = general(stats.sum).parse().unwrap_or(stats.sum);
        stats
    }

    /// Tab-separated text of an area, for the clipboard.
    pub fn copy_text(&self, sheet: usize, area: Area) -> String {
        let Some(s) = self.state.sheets.get(sheet) else {
            return String::new();
        };
        let r2 = area.r2.min(s.last_row().max(area.r1 + 1) - 1);
        let c2 = area.c2.min(s.width_used.max(area.c1 + 1) - 1);
        let mut out = String::new();
        for r in area.r1..=r2 {
            if s.filtered.contains(&r) {
                continue;
            }
            for c in area.c1..=c2 {
                if c > area.c1 {
                    out.push('\t');
                }
                let text = self.shown(sheet, r, c);
                if text.contains(['\t', '\n', '"']) {
                    out.push('"');
                    out.push_str(&text.replace('"', "\"\""));
                    out.push('"');
                } else {
                    out.push_str(&text);
                }
            }
            out.push_str("\r\n");
        }
        out
    }

    /// Ctrl+arrow: the edge of the block of filled cells, or the next filled cell.
    pub fn edge(&self, sheet: usize, row: u32, col: u32, dr: i32, dc: i32) -> (u32, u32) {
        let Some(s) = self.state.sheets.get(sheet) else {
            return (row, col);
        };
        let (last_row, last_col) = (s.last_row(), s.width_used);
        let filled = |r: u32, c: u32| s.cell(r, c).is_some_and(|c| !c.value.is_empty());
        let step = |r: u32, c: u32| -> Option<(u32, u32)> {
            let r = r.checked_add_signed(dr).filter(|r| *r < MAX_ROWS)?;
            let c = c.checked_add_signed(dc).filter(|c| *c < MAX_COLS)?;
            Some((r, c))
        };
        let end = |r: u32, c: u32| {
            let line = |d: i32, now: u32, max: u32| match d {
                0 => now,
                d if d < 0 => 0,
                _ => max - 1,
            };
            (line(dr, r, MAX_ROWS), line(dc, c, MAX_COLS))
        };
        let Some(next) = step(row, col) else {
            return (row, col);
        };
        let in_block = filled(row, col) && filled(next.0, next.1);
        let mut at = next;
        loop {
            // Nothing is filled beyond the used part.
            let beyond = (dr > 0 && at.0 >= last_row) || (dc > 0 && at.1 >= last_col);
            if beyond && !in_block {
                return end(row, col);
            }
            if !in_block && filled(at.0, at.1) {
                return at;
            }
            match step(at.0, at.1) {
                Some(n) if in_block && !filled(n.0, n.1) => return at,
                Some(n) => at = n,
                None => return at,
            }
        }
    }

    /// The block of filled cells around a cell, as used by sorting, filters and charts.
    pub fn region(&self, sheet: usize, row: u32, col: u32) -> Area {
        let Some(s) = self.state.sheets.get(sheet) else {
            return Area::cell(row, col);
        };
        let mut area = Area::cell(row, col);
        loop {
            let ring = Area {
                r1: area.r1.saturating_sub(1),
                c1: area.c1.saturating_sub(1),
                r2: (area.r2 + 1).min(MAX_ROWS - 1),
                c2: (area.c2 + 1).min(MAX_COLS - 1),
            };
            let mut grown = area;
            s.each(ring, |r, c, cell| {
                if !cell.value.is_empty() && !area.contains(r, c) {
                    grown = Area {
                        r1: grown.r1.min(r),
                        c1: grown.c1.min(c),
                        r2: grown.r2.max(r),
                        c2: grown.c2.max(c),
                    };
                }
            });
            if grown == area {
                return area;
            }
            area = grown;
        }
    }

    /// The different texts in a filter column, and whether each is visible.
    pub fn filter_values(&self, sheet: usize, col: u32) -> Vec<(String, bool)> {
        let Some((s, filter)) = self
            .state
            .sheets
            .get(sheet)
            .and_then(|s| Some((s, s.filter.as_ref()?)))
        else {
            return Vec::new();
        };
        let area = filter.area;
        let mut values: Vec<(Value, String)> = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for r in area.r1 + 1..=area.r2.min(s.last_row().max(1) - 1) {
            let text = self.shown(sheet, r, col);
            if seen.insert(text.to_lowercase()) {
                let value = s.cell(r, col).map_or(Value::Empty, |c| c.value.clone());
                values.push((value, text));
            }
        }
        values.sort_by(|a, b| a.0.compare(&b.0));
        let chosen = filter
            .columns
            .iter()
            .find(|c| c.0 + area.c1 == col)
            .map(|c| &c.1);
        values
            .into_iter()
            .map(|(_, t)| {
                let on = chosen.is_none_or(|c| {
                    c.iter()
                        .any(|x| x.eq_ignore_ascii_case(&t) || x.to_lowercase() == t.to_lowercase())
                });
                (t, on)
            })
            .collect()
    }

    pub fn chart_data(&self, chart: &Chart) -> Vec<SeriesData> {
        let number = |v: &Value| match v {
            Value::Number(n) => Some(*n),
            _ => None,
        };
        let flat = |r: &str| -> Vec<Value> { self.values(r).into_iter().flatten().collect() };
        chart
            .series
            .iter()
            .map(|s| {
                let categories = s.categories.as_deref().map(flat).unwrap_or_default();
                let shown = s
                    .categories
                    .as_deref()
                    .map(|r| self.shown_texts(r))
                    .unwrap_or_default();
                let name = s
                    .name_ref
                    .as_deref()
                    .map(|r| self.shown_texts(r).join(" "))
                    .filter(|n| !n.is_empty())
                    .unwrap_or_else(|| s.name.clone());
                SeriesData {
                    name,
                    categories: shown,
                    x: categories.iter().map(number).collect(),
                    values: flat(&s.values).iter().map(number).collect(),
                }
            })
            .collect()
    }

    fn shown_texts(&self, reference: &str) -> Vec<String> {
        let Some((found, _)) = crate::formula::refs::read(reference) else {
            return Vec::new();
        };
        let Some(index) = found
            .sheet
            .as_deref()
            .map_or(Some(self.state.active), |s| self.state.sheet_index(s))
        else {
            return Vec::new();
        };
        let (s, a) = (&self.state.sheets[index], found.area());
        let (r2, c2) = (
            a.r2.min(s.last_row().max(a.r1 + 1) - 1),
            a.c2.min(s.width_used.max(a.c1 + 1) - 1),
        );
        if u64::from(r2 - a.r1 + 1) * u64::from(c2 - a.c1 + 1) > 200_000 {
            return Vec::new();
        }
        (a.r1..=r2)
            .flat_map(|r| (a.c1..=c2).map(move |c| (r, c)))
            .map(|(r, c)| self.shown(index, r, c))
            .collect()
    }
}
