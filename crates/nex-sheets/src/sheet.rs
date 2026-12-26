use std::sync::Arc;

use imbl::{OrdMap, OrdSet};
use nex_core::xml::Element;

use crate::address::{Area, MAX_COLS, MAX_ROWS, Shift};
use crate::chart::Object;
use crate::formula::Formula;
use crate::value::Value;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Cell {
    pub value: Value,
    pub style: u32,
    pub formula: Option<Arc<Formula>>,
    /// The original shared string when it has formatting inside the text.
    pub rich: Option<Arc<Rich>>,
}

#[derive(Debug, PartialEq)]
pub enum Rich {
    /// The `<si>` element.
    Text(String),
    /// Index of a linked data type or picture in the cell.
    Value(String),
}

impl Cell {
    pub fn is_default(&self) -> bool {
        self.value.is_empty() && self.style == 0 && self.formula.is_none()
    }
}

/// Cells of one row, sorted by column.
#[derive(Debug, Clone, Default)]
pub struct Row(pub Vec<(u32, Cell)>);

impl Row {
    pub fn get(&self, col: u32) -> Option<&Cell> {
        let at = self.0.binary_search_by_key(&col, |c| c.0).ok()?;
        Some(&self.0[at].1)
    }

    pub fn set(&mut self, col: u32, cell: Cell) {
        match self.0.binary_search_by_key(&col, |c| c.0) {
            Ok(at) if cell.is_default() => {
                self.0.remove(at);
            }
            Ok(at) => self.0[at].1 = cell,
            Err(_) if cell.is_default() => {}
            Err(at) => self.0.insert(at, (col, cell)),
        }
    }

    pub fn between(&self, first: u32, last: u32) -> &[(u32, Cell)] {
        let from = self.0.partition_point(|c| c.0 < first);
        let to = self.0.partition_point(|c| c.0 <= last);
        &self.0[from..to]
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct RowInfo {
    /// Points.
    pub height: Option<f64>,
    /// The height was chosen by someone, not calculated.
    pub custom: bool,
    pub hidden: bool,
    pub style: Option<u32>,
    pub outline: Outline,
}

/// Grouping of rows or columns. It is kept, but not shown.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Outline {
    pub level: u8,
    pub collapsed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColInfo {
    pub first: u32,
    pub last: u32,
    /// Characters, as files store it.
    pub width: Option<f64>,
    pub hidden: bool,
    pub style: Option<u32>,
    pub outline: Outline,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Filter {
    pub area: Area,
    /// Column offset inside the area and the texts that stay visible.
    pub columns: Vec<(u32, Vec<String>)>,
    /// Conditions of other kinds, kept as they were in the file.
    pub kept: Vec<Element>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Visibility {
    #[default]
    Visible,
    Hidden,
    /// Hidden in a way that only a macro or NexOffice can undo.
    VeryHidden,
}

/// All fields are cheap to clone, because every undo step keeps a copy.
#[derive(Debug, Clone)]
pub struct Sheet {
    pub id: u32,
    pub name: Arc<str>,
    pub visibility: Visibility,
    pub rows: OrdMap<u32, Arc<Row>>,
    pub row_info: OrdMap<u32, RowInfo>,
    pub filtered: OrdSet<u32>,
    pub cols: Vec<ColInfo>,
    pub merges: Arc<Vec<Area>>,
    /// Frozen rows and columns.
    pub freeze: (u32, u32),
    pub filter: Option<Arc<Filter>>,
    pub objects: Vec<Arc<Object>>,
    pub grid_lines: bool,
    pub default_height: f64,
    pub default_width: f64,
    /// Upper bound of the columns in use.
    pub width_used: u32,
    /// Part of the original package.
    pub part: Option<Arc<str>>,
    /// Worksheet elements NexOffice does not manage, in file order.
    pub extras: Arc<Vec<Element>>,
    /// Has tables or pivot tables, whose own parts describe cell positions.
    pub has_tables: bool,
    /// A chart or macro sheet, which is kept but cannot be shown.
    pub foreign: bool,
    /// Attributes of the worksheet element.
    pub attrs: Arc<Vec<(String, String)>>,
    /// Inserted and removed rows and columns, for parts that are only adjusted when saving.
    pub shifts: Arc<Vec<Shift>>,
}

/// How a sheet is put on paper.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PageSetup {
    pub landscape: bool,
    /// The number files use: 9 is A4, 1 is Letter.
    pub paper: u32,
    /// Shrinks the sheet until all columns fit on one page.
    pub fit_width: bool,
    pub grid_lines: bool,
    pub headings: bool,
}

impl Sheet {
    pub fn page(&self) -> PageSetup {
        let find = |name: &str| self.extras.iter().find(|e| e.name == name);
        let on = |e: Option<&Element>, name: &str| {
            matches!(e.and_then(|e| e.attr(name)), Some("1" | "true"))
        };
        let (setup, options) = (find("pageSetup"), find("printOptions"));
        PageSetup {
            landscape: setup.and_then(|e| e.attr("orientation")) == Some("landscape"),
            paper: setup
                .and_then(|e| e.attr("paperSize")?.parse().ok())
                .unwrap_or(9),
            fit_width: on(
                find("sheetPr").and_then(|e| e.child("pageSetUpPr")),
                "fitToPage",
            ) && setup.and_then(|e| e.attr("fitToWidth")).unwrap_or("1") == "1",
            grid_lines: on(options, "gridLines"),
            headings: on(options, "headings"),
        }
    }

    pub fn set_page(&mut self, page: PageSetup) {
        let mut extras = (*self.extras).clone();
        let mut find = |name: &str| -> usize {
            extras
                .iter()
                .position(|e| e.name == name)
                .unwrap_or_else(|| {
                    extras.push(Element::new(name));
                    extras.len() - 1
                })
        };
        let (setup, options, sheet) = (find("pageSetup"), find("printOptions"), find("sheetPr"));
        let e = &mut extras[setup];
        e.set_attr(
            "orientation",
            if page.landscape {
                "landscape"
            } else {
                "portrait"
            },
        );
        e.set_attr("paperSize", page.paper);
        // The printer settings part can hold another paper size, which would win.
        e.attrs.retain(|(n, _)| {
            !matches!(
                n.as_str(),
                "r:id" | "fitToWidth" | "fitToHeight" | "usePrinterDefaults"
            )
        });
        if page.fit_width {
            e.set_attr("fitToWidth", 1);
            e.set_attr("fitToHeight", 0);
        }
        extras[options].set_attr("gridLines", u8::from(page.grid_lines));
        extras[options].set_attr("headings", u8::from(page.headings));
        let e = &mut extras[sheet];
        if e.child("pageSetUpPr").is_none() {
            e.children
                .push(nex_core::xml::Node::Element(Element::new("pageSetUpPr")));
        }
        if let Some(p) = e.child_mut("pageSetUpPr") {
            p.set_attr("fitToPage", u8::from(page.fit_width));
        }
        self.extras = Arc::new(extras);
    }

    pub fn new(id: u32, name: &str) -> Self {
        Self {
            id,
            name: name.into(),
            visibility: Visibility::Visible,
            rows: OrdMap::new(),
            row_info: OrdMap::new(),
            filtered: OrdSet::new(),
            cols: Vec::new(),
            merges: Arc::default(),
            freeze: (0, 0),
            filter: None,
            objects: Vec::new(),
            grid_lines: true,
            default_height: 15.0,
            default_width: 9.140_625,
            width_used: 0,
            part: None,
            extras: Arc::default(),
            has_tables: false,
            foreign: false,
            attrs: Arc::default(),
            shifts: Arc::default(),
        }
    }

    pub fn is_visible(&self) -> bool {
        self.visibility == Visibility::Visible && !self.foreign
    }

    pub fn cell(&self, row: u32, col: u32) -> Option<&Cell> {
        self.rows.get(&row)?.get(col)
    }

    pub fn set(&mut self, row: u32, col: u32, cell: Cell) {
        if !cell.is_default() {
            self.width_used = self.width_used.max(col + 1);
        } else if self.cell(row, col).is_none() {
            return;
        }
        let line = self.rows.entry(row).or_default();
        Arc::make_mut(line).set(col, cell);
        if line.0.is_empty() {
            self.rows.remove(&row);
        }
    }

    pub fn change(&mut self, row: u32, col: u32, f: impl FnOnce(&mut Cell)) {
        let mut cell = self.cell(row, col).cloned().unwrap_or_else(|| Cell {
            style: self.default_style(row, col),
            ..Cell::default()
        });
        f(&mut cell);
        self.set(row, col, cell);
    }

    /// Style of a cell that does not exist: its row's, then its column's.
    pub fn default_style(&self, row: u32, col: u32) -> u32 {
        self.row_info
            .get(&row)
            .and_then(|r| r.style)
            .or_else(|| self.col_info(col).and_then(|c| c.style))
            .unwrap_or(0)
    }

    pub fn style_at(&self, row: u32, col: u32) -> u32 {
        self.cell(row, col)
            .map_or_else(|| self.default_style(row, col), |c| c.style)
    }

    pub fn col_info(&self, col: u32) -> Option<&ColInfo> {
        let at = self.cols.partition_point(|c| c.last < col);
        self.cols.get(at).filter(|c| c.first <= col)
    }

    /// Changes the settings of a range of columns, splitting existing spans where needed.
    pub fn change_cols(&mut self, first: u32, last: u32, f: impl Fn(&mut ColInfo)) {
        let mut out: Vec<ColInfo> = Vec::with_capacity(self.cols.len() + 3);
        let mut next = first;
        let blank = |first, last| ColInfo {
            first,
            last,
            width: None,
            hidden: false,
            style: None,
            outline: Outline::default(),
        };
        for span in &self.cols {
            if span.last < first || span.first > last {
                if span.first > last && next <= last {
                    let mut gap = blank(next, last);
                    f(&mut gap);
                    out.push(gap);
                    next = last + 1;
                }
                out.push(*span);
                continue;
            }
            if span.first < first {
                out.push(ColInfo {
                    last: first - 1,
                    ..*span
                });
            }
            let from = span.first.max(first);
            if from > next {
                let mut gap = blank(next, from - 1);
                f(&mut gap);
                out.push(gap);
            }
            let to = span.last.min(last);
            let mut middle = ColInfo {
                first: from,
                last: to,
                ..*span
            };
            f(&mut middle);
            out.push(middle);
            next = to + 1;
            if span.last > last {
                out.push(ColInfo {
                    first: last + 1,
                    ..*span
                });
            }
        }
        if next <= last {
            let mut gap = blank(next, last);
            f(&mut gap);
            out.push(gap);
        }
        out.retain(|c| c.width.is_some() || c.hidden || c.style.is_some() || c.outline.level > 0);
        self.cols = out;
    }

    pub fn each(&self, area: Area, mut f: impl FnMut(u32, u32, &Cell)) {
        for (row, line) in self.rows.range(area.r1..=area.r2) {
            for (col, cell) in line.between(area.c1, area.c2) {
                f(*row, *col, cell);
            }
        }
    }

    /// The smallest area from A1 that holds every value.
    pub fn used(&self) -> (u32, u32) {
        let (mut rows, mut cols) = (0, 0);
        for (row, line) in &self.rows {
            if let Some((col, _)) = line.0.iter().rev().find(|(_, c)| !c.value.is_empty()) {
                rows = row + 1;
                cols = cols.max(col + 1);
            }
        }
        (rows, cols)
    }

    pub fn last_row(&self) -> u32 {
        self.rows.get_max().map_or(0, |(r, _)| r + 1)
    }

    pub fn merge_at(&self, row: u32, col: u32) -> Option<Area> {
        self.merges.iter().copied().find(|m| m.contains(row, col))
    }

    /// Moves everything after rows or columns were inserted or removed. Formula text is
    /// adjusted by the workbook, because other sheets are affected too.
    pub fn shift(&mut self, shift: &Shift) {
        if shift.rows {
            let (before, after) = self.rows.clone().split(&shift.at);
            let mut rows = before;
            let at_line = self.rows.get(&shift.at).cloned();
            for (row, line) in at_line.map(|l| (shift.at, l)).into_iter().chain(after) {
                if let Some(row) = shift.index(row) {
                    rows.insert(row, line);
                }
            }
            self.rows = rows;
            let above = shift
                .at
                .checked_sub(1)
                .and_then(|r| self.row_info.get(&r).copied());
            self.row_info = self
                .row_info
                .iter()
                .filter_map(|(r, i)| Some((shift.index(*r)?, *i)))
                .collect();
            if let (true, Some(info)) = (shift.insert, above.filter(|i| i.style.is_some())) {
                for r in shift.at..shift.at + shift.count {
                    self.row_info.insert(
                        r,
                        RowInfo {
                            hidden: false,
                            ..info
                        },
                    );
                }
            }
            self.filtered = self
                .filtered
                .iter()
                .filter_map(|r| shift.index(*r))
                .collect();
        } else {
            let mut width = 0;
            let mut rows = OrdMap::new();
            for (row, line) in &self.rows {
                if line.0.last().is_none_or(|c| c.0 < shift.at) {
                    width = width.max(line.0.last().map_or(0, |c| c.0 + 1));
                    rows.insert(*row, line.clone());
                    continue;
                }
                let cells: Vec<_> = line
                    .0
                    .iter()
                    .filter_map(|(c, cell)| Some((shift.index(*c)?, cell.clone())))
                    .collect();
                if let Some(last) = cells.last() {
                    width = width.max(last.0 + 1);
                    rows.insert(*row, Arc::new(Row(cells)));
                }
            }
            self.rows = rows;
            self.width_used = width;
            self.cols = self
                .cols
                .iter()
                .filter_map(|c| {
                    let (first, last) = shift.span(c.first, c.last)?;
                    Some(ColInfo { first, last, ..*c })
                })
                .collect();
        }
        self.merges = Arc::new(
            self.merges
                .iter()
                .filter_map(|m| shift.area(*m))
                .filter(|m| m.rows() > 1 || m.cols() > 1)
                .collect(),
        );
        self.filter = self.filter.take().and_then(|f| {
            let area = shift.area(f.area)?;
            let mut filter = (*f).clone();
            if !shift.rows {
                filter.columns = filter
                    .columns
                    .into_iter()
                    .filter_map(|(c, v)| Some((shift.index(f.area.c1 + c)? - area.c1, v)))
                    .collect();
                filter.kept = Vec::new();
            }
            filter.area = area;
            Some(Arc::new(filter))
        });
        let (rows, cols) = &mut self.freeze;
        let line = if shift.rows { rows } else { cols };
        if *line > shift.at {
            *line = if shift.insert {
                *line + shift.count
            } else {
                line.saturating_sub(shift.count).max(shift.at)
            };
        }
        for object in &mut self.objects {
            Arc::make_mut(object).shift(shift);
        }
        // Array formulas also store the range they fill.
        let mut arrays = Vec::new();
        for (row, line) in &self.rows {
            for (col, cell) in &line.0 {
                if let Some(f) = cell.formula.as_ref().filter(|f| !f.kept.is_empty()) {
                    arrays.push((*row, *col, f.clone()));
                }
            }
        }
        for (row, col, old) in arrays {
            let mut formula = Formula::keep(&old.text, old.kept.clone());
            for (name, value) in &mut formula.kept {
                if name == "ref"
                    && let Some(area) = Area::parse(value).and_then(|a| shift.area(a))
                {
                    *value = area.to_string();
                }
            }
            self.change(row, col, |c| c.formula = Some(Arc::new(formula)));
        }
        Arc::make_mut(&mut self.shifts).push(*shift);
        if !self.extras.is_empty() {
            let mut extras = (*self.extras).clone();
            extras.retain_mut(|e| shift_element(e, shift));
            self.extras = Arc::new(extras);
        }
    }

    pub fn limit(rows: bool) -> u32 {
        if rows { MAX_ROWS } else { MAX_COLS }
    }
}

/// Adjusts `ref` and `sqref` attributes in elements that are carried along. Returns false
/// when nothing the element applies to is left.
fn shift_element(element: &mut Element, shift: &Shift) -> bool {
    if element.name == "xm:sqref" {
        let moved = shift_areas(&element.text_content(), shift);
        element.children = vec![nex_core::xml::Node::Text(moved.clone())];
        return !moved.is_empty();
    }
    // Counts are optional and would be wrong once a child is gone.
    element.attrs.retain(|(name, _)| name != "count");
    for (name, value) in &mut element.attrs {
        if name != "ref" && name != "sqref" {
            continue;
        }
        *value = shift_areas(value, shift);
        if value.is_empty() {
            return false;
        }
    }
    element.children.retain_mut(|n| match n {
        nex_core::xml::Node::Element(e) => shift_element(e, shift),
        nex_core::xml::Node::Text(_) => true,
    });
    true
}

fn shift_areas(text: &str, shift: &Shift) -> String {
    text.split_whitespace()
        .filter_map(|part| match Area::parse(part) {
            Some(area) => shift.area(area).map(|a| a.to_string()),
            None => Some(part.to_owned()),
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn column_spans_split_and_fill_gaps() {
        let mut sheet = Sheet::new(1, "S");
        sheet.change_cols(2, 8, |c| c.width = Some(10.0));
        sheet.change_cols(4, 5, |c| c.width = Some(20.0));
        sheet.change_cols(0, 2, |c| c.hidden = true);
        let spans: Vec<_> = sheet
            .cols
            .iter()
            .map(|c| (c.first, c.last, c.width, c.hidden))
            .collect();
        assert_eq!(
            spans,
            [
                (0, 1, None, true),
                (2, 2, Some(10.0), true),
                (3, 3, Some(10.0), false),
                (4, 5, Some(20.0), false),
                (6, 8, Some(10.0), false),
            ]
        );
        assert_eq!(sheet.col_info(5).and_then(|c| c.width), Some(20.0));
        assert!(sheet.col_info(9).is_none());
    }
}
