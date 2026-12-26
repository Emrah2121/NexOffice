//! Every change a user can make. Each one is a single undo step.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use nex_core::{Error, Result};
use serde::{Deserialize, Serialize};

use crate::address::{Area, MAX_COLS, MAX_ROWS, Shift};
use crate::chart::{Body, Chart, Corner, Object, rewrite_formulas};
use crate::formula::{Formula, refs};
use crate::input;
use crate::sheet::{Cell, Filter, PageSetup, Row, Sheet, Visibility};
use crate::style::StylePatch;
use crate::value::Value;
use crate::workbook::{Dirty, State, Workbook};

#[derive(Debug, Clone, Deserialize)]
pub struct Input {
    pub row: u32,
    pub col: u32,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PasteMode {
    All,
    Values,
    Formats,
    Formulas,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum What {
    All,
    Contents,
    Formats,
}

#[derive(Debug, Clone, Copy, Deserialize)]
pub struct SortKey {
    pub col: u32,
    #[serde(default)]
    pub descending: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "do", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Edit {
    Input {
        sheet: usize,
        cells: Vec<Input>,
    },
    Clear {
        sheet: usize,
        areas: Vec<Area>,
        what: What,
    },
    Format {
        sheet: usize,
        areas: Vec<Area>,
        patch: StylePatch,
    },
    Paste {
        sheet: usize,
        row: u32,
        col: u32,
        from_sheet: usize,
        from: Area,
        mode: PasteMode,
        cut: bool,
        #[serde(default)]
        into: Option<Area>,
    },
    PasteText {
        sheet: usize,
        row: u32,
        col: u32,
        text: String,
    },
    Fill {
        sheet: usize,
        from: Area,
        to: Area,
    },
    Insert {
        sheet: usize,
        rows: bool,
        at: u32,
        count: u32,
    },
    Delete {
        sheet: usize,
        rows: bool,
        at: u32,
        count: u32,
    },
    Resize {
        sheet: usize,
        rows: bool,
        first: u32,
        last: u32,
        size: Option<f64>,
    },
    Hide {
        sheet: usize,
        rows: bool,
        first: u32,
        last: u32,
        hidden: bool,
    },
    Merge {
        sheet: usize,
        area: Area,
    },
    Unmerge {
        sheet: usize,
        area: Area,
    },
    Sort {
        sheet: usize,
        area: Area,
        keys: Vec<SortKey>,
        header: bool,
    },
    SetFilter {
        sheet: usize,
        area: Option<Area>,
    },
    FilterColumn {
        sheet: usize,
        col: u32,
        visible: Option<Vec<String>>,
    },
    Freeze {
        sheet: usize,
        rows: u32,
        cols: u32,
    },
    GridLines {
        sheet: usize,
        visible: bool,
    },
    PageSetup {
        sheet: usize,
        page: PageSetup,
    },
    AddSheet {
        #[serde(default)]
        name: Option<String>,
    },
    DeleteSheet {
        sheet: usize,
    },
    RenameSheet {
        sheet: usize,
        name: String,
    },
    MoveSheet {
        sheet: usize,
        to: usize,
    },
    DuplicateSheet {
        sheet: usize,
    },
    ShowSheet {
        sheet: usize,
        visible: bool,
    },
    AddChart {
        sheet: usize,
        chart: Chart,
        from: Corner,
        to: Corner,
    },
    ChangeChart {
        sheet: usize,
        id: u32,
        chart: Chart,
    },
    MoveObject {
        sheet: usize,
        id: u32,
        from: Corner,
        to: Corner,
    },
    DeleteObject {
        sheet: usize,
        id: u32,
    },
    Replace {
        sheet: usize,
        find: String,
        with: String,
        match_case: bool,
        whole: bool,
    },
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Applied {
    /// Something other than cell contents changed, such as sheets, sizes or charts.
    pub layout: bool,
    pub circular: bool,
    /// What to select afterwards.
    pub select: Option<Area>,
    /// Number of replacements.
    pub count: Option<usize>,
}

const MAX_CELLS: u64 = 5_000_000;

fn label(edit: &Edit) -> &'static str {
    match edit {
        Edit::Input { .. } => "Typing",
        Edit::Clear { .. } => "Clear",
        Edit::Format { .. } => "Formatting",
        Edit::Paste { .. } | Edit::PasteText { .. } => "Paste",
        Edit::Fill { .. } => "Fill",
        Edit::Insert { .. } => "Insert",
        Edit::Delete { .. } => "Delete",
        Edit::Resize { .. } => "Resize",
        Edit::Hide { hidden, .. } => {
            if *hidden {
                "Hide"
            } else {
                "Unhide"
            }
        }
        Edit::Merge { .. } => "Merge cells",
        Edit::Unmerge { .. } => "Unmerge cells",
        Edit::Sort { .. } => "Sort",
        Edit::SetFilter { .. } | Edit::FilterColumn { .. } => "Filter",
        Edit::Freeze { .. } => "Freeze panes",
        Edit::GridLines { .. } => "Gridlines",
        Edit::PageSetup { .. } => "Page setup",
        Edit::AddSheet { .. } => "Add sheet",
        Edit::DeleteSheet { .. } => "Delete sheet",
        Edit::RenameSheet { .. } => "Rename sheet",
        Edit::MoveSheet { .. } => "Move sheet",
        Edit::DuplicateSheet { .. } => "Duplicate sheet",
        Edit::ShowSheet { .. } => "Show or hide sheet",
        Edit::AddChart { .. } => "Add chart",
        Edit::ChangeChart { .. } => "Change chart",
        Edit::MoveObject { .. } => "Move",
        Edit::DeleteObject { .. } => "Delete object",
        Edit::Replace { .. } => "Replace",
    }
}

/// How many lines a paragraph takes when `fits` characters go on one line.
fn wrapped_lines(text: &str, fits: f64) -> u32 {
    let (mut lines, mut used) = (1, 0.0);
    for word in text.split(' ') {
        let length = word.chars().count() as f64;
        if used > 0.0 && used + 1.0 + length > fits {
            lines += 1;
            used = 0.0;
        }
        if length > fits {
            lines += (length / fits).ceil() as u32 - 1;
            used = length % fits;
        } else {
            used += length + if used > 0.0 { 1.0 } else { 0.0 };
        }
    }
    lines
}

fn check(area: Area) -> Result<Area> {
    if area.is_valid() {
        Ok(area)
    } else {
        Err(Error::invalid("The range is outside the sheet."))
    }
}

impl Workbook {
    pub fn apply(&mut self, edit: Edit) -> Result<Applied> {
        let name = label(&edit);
        let before = self.state.clone();
        match self.change(edit) {
            Ok(applied) => {
                self.remember(name, before);
                Ok(applied)
            }
            Err(error) => {
                self.state = before;
                self.forget_graph();
                Err(error)
            }
        }
    }

    fn sheet_mut(&mut self, index: usize) -> Result<&mut Sheet> {
        self.state
            .sheets
            .get_mut(index)
            .map(Arc::make_mut)
            .ok_or_else(|| Error::invalid("The sheet does not exist."))
    }

    /// Turns typed text into a cell's content, keeping its formatting where that makes sense.
    fn enter(&mut self, sheet: usize, row: u32, col: u32, text: &str) -> Result<()> {
        if row >= MAX_ROWS || col >= MAX_COLS {
            return Err(Error::invalid("The cell is outside the sheet."));
        }
        if text.chars().count() > 32_767 {
            return Err(Error::invalid("A cell can hold at most 32,767 characters."));
        }
        let index = self.state.sheets[sheet].style_at(row, col);
        let mut style = index;
        let (mut value, mut formula) = (Value::Empty, None);
        let current = self.style(index).clone();
        if let Some(body) = text.strip_prefix('=').filter(|b| !b.trim().is_empty()) {
            let parsed = Formula::parse(body.trim()).map_err(Error::invalid)?;
            if !parsed.is_calculated() {
                return Err(Error::invalid(
                    "This formula uses something NexOffice cannot calculate, so it was not entered.",
                ));
            }
            formula = Some(Arc::new(parsed));
        } else if let Some(quoted) = text.strip_prefix('\'') {
            value = Value::text(quoted);
        } else if &*current.format == "@" && !text.is_empty() {
            value = Value::text(text);
        } else {
            let (parsed, format) = input::parse(text);
            value = parsed;
            if let Some(format) = format
                && &*current.format == "General"
            {
                style = self.intern(crate::style::Style {
                    format: format.into(),
                    ..current
                });
            }
        }
        self.sheet_mut(sheet)?.set(
            row,
            col,
            Cell {
                value,
                style,
                formula,
                rich: None,
            },
        );
        Ok(())
    }

    fn change(&mut self, edit: Edit) -> Result<Applied> {
        let mut applied = Applied::default();
        let count = self.state.sheets.len();
        let mut dirty: Vec<(usize, u32, u32)> = Vec::new();
        match edit {
            Edit::Input { sheet, cells } => {
                self.sheet_mut(sheet)?;
                let mut formulas = false;
                for c in &cells {
                    // Merged cells keep their content in the first one.
                    let at = self.state.sheets[sheet].merge_at(c.row, c.col);
                    let (row, col) = at.map_or((c.row, c.col), |m| (m.r1, m.c1));
                    let old = self
                        .cell(sheet, row, col)
                        .is_some_and(|c| c.formula.is_some());
                    self.enter(sheet, row, col, &c.text)?;
                    formulas |= old
                        || self
                            .cell(sheet, row, col)
                            .is_some_and(|c| c.formula.is_some());
                    dirty.push((sheet, row, col));
                }
                if formulas {
                    self.forget_graph();
                }
                for c in &cells {
                    applied.layout |= self.fit_rows(sheet, c.row, c.row)?;
                }
            }
            Edit::Clear { sheet, areas, what } => {
                let s = self.sheet_mut(sheet)?;
                for area in areas {
                    let area = check(area)?;
                    let mut places = Vec::new();
                    s.each(area, |r, c, _| places.push((r, c)));
                    for (r, c) in places {
                        if what == What::Formats {
                            s.change(r, c, |cell| cell.style = 0);
                            continue;
                        }
                        let style = if what == What::All {
                            0
                        } else {
                            s.style_at(r, c)
                        };
                        s.set(
                            r,
                            c,
                            Cell {
                                style,
                                ..Cell::default()
                            },
                        );
                        dirty.push((sheet, r, c));
                    }
                }
                self.forget_graph();
            }
            Edit::Format {
                sheet,
                areas,
                patch,
            } => {
                applied.layout = areas
                    .iter()
                    .any(|a| a.r2 == MAX_ROWS - 1 || a.c2 == MAX_COLS - 1);
                for area in areas {
                    self.format(sheet, check(area)?, &patch)?;
                    if patch.size.is_some() || patch.wrap.is_some() {
                        applied.layout |= self.fit_rows(sheet, area.r1, area.r2)?;
                    }
                }
                return Ok(applied);
            }
            Edit::Paste {
                sheet,
                row,
                col,
                from_sheet,
                from,
                mode,
                cut,
                into,
            } => {
                let area =
                    self.paste(sheet, (row, col), from_sheet, check(from)?, mode, cut, into)?;
                applied.select = Some(area);
                applied.layout = true;
                self.forget_graph();
                applied.circular = self.recalculate(&Dirty::All);
                return Ok(applied);
            }
            Edit::PasteText {
                sheet,
                row,
                col,
                text,
            } => {
                self.sheet_mut(sheet)?;
                let rows = crate::csv::parse(&text, '\t');
                let width = rows.iter().map(Vec::len).max().unwrap_or(0) as u32;
                if rows.is_empty() || width == 0 {
                    return Err(Error::invalid("There is nothing to paste."));
                }
                let area = check(Area::new(
                    row,
                    col,
                    row + rows.len() as u32 - 1,
                    col + width - 1,
                ))
                .map_err(|_| Error::invalid("The pasted cells do not fit on the sheet."))?;
                for (r, line) in rows.iter().enumerate() {
                    for (c, text) in line.iter().enumerate() {
                        let (r, c) = (row + r as u32, col + c as u32);
                        // Text that only looks like a formula stays text.
                        if self.enter(sheet, r, c, text).is_err() {
                            self.enter(sheet, r, c, &format!("'{text}"))?;
                        }
                        dirty.push((sheet, r, c));
                    }
                }
                applied.select = Some(area);
                self.forget_graph();
            }
            Edit::Fill { sheet, from, to } => {
                self.sheet_mut(sheet)?;
                self.fill(sheet, check(from)?, check(to)?)?;
                applied.select = Some(to);
                self.forget_graph();
                applied.circular = self.recalculate(&Dirty::All);
                return Ok(applied);
            }
            Edit::Insert {
                sheet,
                rows,
                at,
                count,
            } => {
                self.structure(
                    sheet,
                    Shift {
                        rows,
                        at,
                        count,
                        insert: true,
                    },
                )?;
                applied.layout = true;
                applied.circular = self.recalculate(&Dirty::All);
                return Ok(applied);
            }
            Edit::Delete {
                sheet,
                rows,
                at,
                count,
            } => {
                self.structure(
                    sheet,
                    Shift {
                        rows,
                        at,
                        count,
                        insert: false,
                    },
                )?;
                applied.layout = true;
                applied.circular = self.recalculate(&Dirty::All);
                return Ok(applied);
            }
            Edit::Resize {
                sheet,
                rows,
                first,
                last,
                size,
            } => {
                let s = self.sheet_mut(sheet)?;
                lines(rows, first, last)?;
                if rows {
                    for r in first..=last {
                        let mut info = s.row_info.get(&r).copied().unwrap_or_default();
                        info.custom = size.is_some();
                        info.height = size.map(|h| h.clamp(2.0, 409.0));
                        s.row_info.insert(r, info);
                    }
                } else {
                    s.change_cols(first, last, |c| c.width = size.map(|w| w.clamp(0.5, 255.0)));
                }
                applied.layout = true;
                return Ok(applied);
            }
            Edit::Hide {
                sheet,
                rows,
                first,
                last,
                hidden,
            } => {
                let s = self.sheet_mut(sheet)?;
                lines(rows, first, last)?;
                if rows {
                    for r in first..=last.min(s.last_row().max(first + 10_000)) {
                        let mut info = s.row_info.get(&r).copied().unwrap_or_default();
                        info.hidden = hidden;
                        s.row_info.insert(r, info);
                        if !hidden {
                            s.filtered.remove(&r);
                        }
                    }
                } else {
                    s.change_cols(first, last, |c| c.hidden = hidden);
                }
                applied.layout = true;
                return Ok(applied);
            }
            Edit::Merge { sheet, area } => {
                let area = check(area)?;
                let s = self.sheet_mut(sheet)?;
                if area.rows() == 1 && area.cols() == 1 {
                    return Err(Error::invalid("Select more than one cell to merge."));
                }
                if area.rows() == MAX_ROWS || area.cols() == MAX_COLS {
                    return Err(Error::invalid("Whole rows and columns cannot be merged."));
                }
                let mut merges = (*s.merges).clone();
                merges.retain(|m| m.intersect(&area).is_none());
                merges.push(area);
                // The first value, reading along the rows, becomes the content.
                let mut first = None;
                let mut places = Vec::new();
                s.each(area, |r, c, cell| {
                    if !cell.value.is_empty() || cell.formula.is_some() {
                        first.get_or_insert_with(|| cell.clone());
                    }
                    places.push((r, c));
                });
                let style = s.style_at(area.r1, area.c1);
                for (r, c) in places {
                    s.change(r, c, |cell| {
                        *cell = Cell {
                            style: cell.style,
                            ..Cell::default()
                        }
                    });
                    dirty.push((sheet, r, c));
                }
                if let Some(cell) = first {
                    s.set(area.r1, area.c1, Cell { style, ..cell });
                    dirty.push((sheet, area.r1, area.c1));
                }
                s.merges = Arc::new(merges);
                applied.layout = true;
                self.forget_graph();
            }
            Edit::Unmerge { sheet, area } => {
                let s = self.sheet_mut(sheet)?;
                let kept: Vec<Area> = s
                    .merges
                    .iter()
                    .copied()
                    .filter(|m| m.intersect(&area).is_none())
                    .collect();
                s.merges = Arc::new(kept);
                applied.layout = true;
                return Ok(applied);
            }
            Edit::Sort {
                sheet,
                area,
                keys,
                header,
            } => {
                self.sort(sheet, check(area)?, &keys, header)?;
                applied.layout = true;
                self.forget_graph();
                applied.circular = self.recalculate(&Dirty::All);
                return Ok(applied);
            }
            Edit::SetFilter { sheet, area } => {
                let s = self.sheet_mut(sheet)?;
                let filter = match area {
                    Some(a) => Some(Filter {
                        area: check(a)?,
                        columns: Vec::new(),
                        kept: Vec::new(),
                    }),
                    None => None,
                };
                s.filter = filter.map(Arc::new);
                self.run_filter(sheet)?;
                applied.layout = true;
            }
            Edit::FilterColumn {
                sheet,
                col,
                visible,
            } => {
                let s = self.sheet_mut(sheet)?;
                let Some(filter) = &s.filter else {
                    return Err(Error::invalid("Turn on the filter first."));
                };
                let mut filter = (**filter).clone();
                if col < filter.area.c1 || col > filter.area.c2 {
                    return Err(Error::invalid("The column is not part of the filter."));
                }
                let offset = col - filter.area.c1;
                filter.columns.retain(|c| c.0 != offset);
                filter
                    .kept
                    .retain(|e| e.attr("colId").and_then(|v| v.parse().ok()) != Some(offset));
                if let Some(visible) = visible {
                    filter.columns.push((offset, visible));
                    filter.columns.sort_by_key(|c| c.0);
                }
                s.filter = Some(Arc::new(filter));
                self.run_filter(sheet)?;
                applied.layout = true;
            }
            Edit::Freeze { sheet, rows, cols } => {
                self.sheet_mut(sheet)?.freeze = (rows.min(1000), cols.min(200));
                applied.layout = true;
                return Ok(applied);
            }
            Edit::GridLines { sheet, visible } => {
                self.sheet_mut(sheet)?.grid_lines = visible;
                applied.layout = true;
                return Ok(applied);
            }
            Edit::PageSetup { sheet, page } => {
                self.sheet_mut(sheet)?.set_page(page);
                applied.layout = true;
                return Ok(applied);
            }
            Edit::AddSheet { name } => {
                let name = match name {
                    Some(name) => self.valid_name(&name, None)?,
                    None => self.free_name("Sheet"),
                };
                let sheet = self.new_sheet(&name);
                let at = (self.state.active + 1).min(count);
                self.state.sheets.insert(at, Arc::new(sheet));
                self.state.active = at;
                applied.layout = true;
                self.forget_graph();
                applied.circular = self.recalculate(&Dirty::All);
                return Ok(applied);
            }
            Edit::DeleteSheet { sheet } => {
                self.sheet_mut(sheet)?;
                let visible = self.state.sheets.iter().filter(|s| s.is_visible()).count();
                if visible == 1 && self.state.sheets[sheet].is_visible() {
                    return Err(Error::invalid(
                        "A workbook needs at least one visible sheet.",
                    ));
                }
                let gone = self.state.sheets.remove(sheet);
                self.rewrite_all(&|_, text| {
                    refs::rewrite(text, &mut |r| {
                        r.sheet
                            .as_deref()
                            .filter(|s| refs::same_name(s, &gone.name))
                            .map(|_| "#REF!".into())
                    })
                });
                Arc::make_mut(&mut self.state.names).retain(|n| n.sheet != Some(gone.id));
                self.state.active = self.nearest_visible(sheet.min(count - 2));
                applied.layout = true;
                self.forget_graph();
                applied.circular = self.recalculate(&Dirty::All);
                return Ok(applied);
            }
            Edit::RenameSheet { sheet, name } => {
                let name = self.valid_name(&name, Some(sheet))?;
                let old = self.sheet_mut(sheet)?.name.clone();
                self.sheet_mut(sheet)?.name = name.as_str().into();
                self.rewrite_all(&|_, text| refs::rename_sheet(text, &old, &name));
                applied.layout = true;
                self.forget_graph();
                applied.circular = self.recalculate(&Dirty::All);
                return Ok(applied);
            }
            Edit::MoveSheet { sheet, to } => {
                self.sheet_mut(sheet)?;
                let moved = self.state.sheets.remove(sheet);
                let to = to.min(count - 1);
                self.state.sheets.insert(to, moved);
                self.state.active = to;
                applied.layout = true;
                self.forget_graph();
                return Ok(applied);
            }
            Edit::DuplicateSheet { sheet } => {
                self.sheet_mut(sheet)?;
                let source = self.state.sheets[sheet].clone();
                if source.has_tables || source.foreign {
                    return Err(Error::invalid(
                        "This sheet has a table or pivot table, which NexOffice cannot duplicate safely.",
                    ));
                }
                let name = self.free_name(&format!(
                    "{} ",
                    source.name.chars().take(25).collect::<String>()
                ));
                let id = self.new_sheet(&name).id;
                let mut copy = (*source).clone();
                copy.id = id;
                copy.name = name.as_str().into();
                copy.part = None;
                copy.shifts = Arc::default();
                copy.visibility = Visibility::Visible;
                // These elements point to parts that belong to the original sheet.
                Arc::make_mut(&mut copy.extras).retain(|e| {
                    matches!(
                        e.name.as_str(),
                        "conditionalFormatting" | "dataValidations" | "pageMargins" | "sheetPr"
                    )
                });
                copy.objects.retain(|o| !matches!(o.body, Body::Other(_)));
                let first = self.next_object();
                for (next, object) in (first..).zip(copy.objects.iter_mut()) {
                    let object = Arc::make_mut(object);
                    object.id = next;
                    object.anchor = None;
                    object.part = None;
                    if let Body::Chart(chart) = &mut object.body {
                        chart.original = None;
                        chart.rewrite(&|text| refs::rename_sheet(text, &source.name, &name));
                    }
                }
                self.state.sheets.insert(sheet + 1, Arc::new(copy));
                self.state.active = sheet + 1;
                applied.layout = true;
                self.forget_graph();
                applied.circular = self.recalculate(&Dirty::All);
                return Ok(applied);
            }
            Edit::ShowSheet { sheet, visible } => {
                self.sheet_mut(sheet)?.visibility = if visible {
                    Visibility::Visible
                } else {
                    Visibility::Hidden
                };
                if !self.state.sheets.iter().any(|s| s.is_visible()) {
                    return Err(Error::invalid(
                        "A workbook needs at least one visible sheet.",
                    ));
                }
                self.state.active = if visible {
                    sheet
                } else {
                    self.nearest_visible(self.state.active)
                };
                applied.layout = true;
                return Ok(applied);
            }
            Edit::AddChart {
                sheet,
                chart,
                from,
                to,
            } => {
                check_chart(&chart)?;
                let id = self.next_object();
                let object = Object {
                    id,
                    from,
                    to,
                    body: Body::Chart(chart),
                    anchor: None,
                    part: None,
                    placed: true,
                };
                self.sheet_mut(sheet)?.objects.push(Arc::new(object));
                applied.layout = true;
                return Ok(applied);
            }
            Edit::ChangeChart { sheet, id, chart } => {
                check_chart(&chart)?;
                let object = self.object(sheet, id)?;
                object.body = Body::Chart(chart);
                applied.layout = true;
                return Ok(applied);
            }
            Edit::MoveObject {
                sheet,
                id,
                from,
                to,
            } => {
                let object = self.object(sheet, id)?;
                (object.from, object.to) = (from, to);
                object.placed = true;
                applied.layout = true;
                return Ok(applied);
            }
            Edit::DeleteObject { sheet, id } => {
                self.object(sheet, id)?;
                self.sheet_mut(sheet)?.objects.retain(|o| o.id != id);
                applied.layout = true;
                return Ok(applied);
            }
            Edit::Replace {
                sheet,
                find,
                with,
                match_case,
                whole,
            } => {
                self.sheet_mut(sheet)?;
                let hits = self.find(sheet, &find, match_case, whole);
                for (row, col) in &hits {
                    let text = self.input_text(sheet, *row, *col);
                    let new = if whole {
                        with.clone()
                    } else {
                        replace_text(&text, &find, &with, match_case)
                    };
                    self.enter(sheet, *row, *col, &new)?;
                    dirty.push((sheet, *row, *col));
                }
                applied.count = Some(hits.len());
                self.forget_graph();
            }
        }
        applied.circular = self.recalculate(&Dirty::Cells(dirty));
        Ok(applied)
    }

    fn object(&mut self, sheet: usize, id: u32) -> Result<&mut Object> {
        self.sheet_mut(sheet)?
            .objects
            .iter_mut()
            .find(|o| o.id == id)
            .map(Arc::make_mut)
            .ok_or_else(|| Error::invalid("The object no longer exists."))
    }

    fn nearest_visible(&self, at: usize) -> usize {
        let visible = |i: &usize| self.state.sheets[*i].is_visible();
        let at = at.min(self.state.sheets.len() - 1);
        (at..self.state.sheets.len())
            .find(visible)
            .or_else(|| (0..at).rev().find(visible))
            .unwrap_or(0)
    }

    fn valid_name(&self, name: &str, own: Option<usize>) -> Result<String> {
        let name = name.trim();
        if name.is_empty() || name.chars().count() > 31 {
            return Err(Error::invalid("A sheet name needs 1 to 31 characters."));
        }
        if name.contains(['\\', '/', '?', '*', '[', ']', ':'])
            || name.starts_with('\'')
            || name.ends_with('\'')
        {
            return Err(Error::invalid(
                "A sheet name cannot contain \\ / ? * [ ] : or start or end with '.",
            ));
        }
        if self.state.sheet_index(name).is_some_and(|i| Some(i) != own) {
            return Err(Error::invalid(format!(
                "There already is a sheet called \"{name}\"."
            )));
        }
        Ok(name.to_owned())
    }

    fn free_name(&self, prefix: &str) -> String {
        (self.state.sheets.len() + usize::from(prefix == "Sheet")..)
            .map(|n| format!("{prefix}{n}"))
            .find(|n| self.state.sheet_index(n).is_none())
            .unwrap_or_default()
    }

    /// Rewrites every formula in the workbook. The callback gets the sheet it is on.
    fn rewrite_all(&mut self, f: &dyn Fn(&str, &str) -> String) {
        for sheet in &mut self.state.sheets {
            let own = sheet.name.clone();
            let mut changes = Vec::new();
            for (row, line) in &sheet.rows {
                for (col, cell) in &line.0 {
                    if let Some(formula) = &cell.formula {
                        let text = f(&own, &formula.text);
                        if text != formula.text {
                            changes.push((*row, *col, reparse(formula, &text)));
                        }
                    }
                }
            }
            let mut extras = (*sheet.extras).clone();
            for extra in &mut extras {
                for name in ["formula", "formula1", "formula2", "xm:f"] {
                    rewrite_formulas(extra, name, &|t| f(&own, t));
                }
            }
            let objects: Vec<Arc<Object>> = sheet
                .objects
                .iter()
                .map(|object| {
                    let mut new = (**object).clone();
                    if let Body::Chart(chart) = &mut new.body {
                        chart.rewrite(&|t| f(&own, t));
                    }
                    if new == **object {
                        object.clone()
                    } else {
                        Arc::new(new)
                    }
                })
                .collect();
            let same = |a: &[Arc<Object>], b: &[Arc<Object>]| {
                a.iter().zip(b).all(|(a, b)| Arc::ptr_eq(a, b))
            };
            if changes.is_empty() && extras == *sheet.extras && same(&objects, &sheet.objects) {
                continue;
            }
            let s = Arc::make_mut(sheet);
            for (row, col, formula) in changes {
                s.change(row, col, |c| c.formula = Some(formula));
            }
            s.extras = Arc::new(extras);
            s.objects = objects;
        }
        let mut names = (*self.state.names).clone();
        for name in &mut names {
            let text = f("", &name.formula.text);
            if text != name.formula.text {
                name.formula = reparse(&name.formula, &text);
            }
        }
        if names != *self.state.names {
            self.state.names = Arc::new(names);
        }
        self.forget_graph();
    }

    fn structure(&mut self, sheet: usize, shift: Shift) -> Result<()> {
        lines(
            shift.rows,
            shift.at,
            shift.at.saturating_add(shift.count.max(1) - 1),
        )?;
        if shift.count == 0 {
            return Err(Error::invalid("There is nothing to insert or delete."));
        }
        let s = self.sheet_mut(sheet)?;
        if s.has_tables {
            return Err(Error::invalid(
                "This sheet has a table or pivot table. Inserting or deleting rows and columns here would damage it.",
            ));
        }
        if shift.insert {
            let last = if shift.rows {
                s.last_row()
            } else {
                s.width_used
            };
            if last > shift.at && last + shift.count > Sheet::limit(shift.rows) {
                return Err(Error::invalid(
                    "That would push cells off the end of the sheet.",
                ));
            }
        }
        let name = s.name.clone();
        s.shift(&shift);
        self.rewrite_all(&|own, text| refs::shift(text, own, &name, &shift));
        Ok(())
    }

    /// Adjusts the height of rows nobody sized by hand to large or wrapped text.
    fn fit_rows(&mut self, sheet: usize, first: u32, last: u32) -> Result<bool> {
        let s = self.state.sheets[sheet].clone();
        let mut changes = Vec::new();
        for (r, line) in s.rows.range(first..=last) {
            let info = s.row_info.get(r).copied().unwrap_or_default();
            if info.custom {
                continue;
            }
            let mut wanted = s.default_height;
            for (c, cell) in &line.0 {
                let style = self.style(cell.style);
                if (!style.wrap && style.size <= 11.0) || cell.value.is_empty() {
                    continue;
                }
                let mut lines = 1;
                if style.wrap && s.merge_at(*r, *c).is_none() {
                    let width = s
                        .col_info(*c)
                        .and_then(|i| i.width)
                        .unwrap_or(s.default_width);
                    // Widths count digits at 11 points; running text is a little narrower.
                    let fits = (width * 11.0 / style.size * 1.08).max(1.0);
                    let text = self.shown(sheet, *r, *c);
                    lines = text.split('\n').map(|l| wrapped_lines(l, fits)).sum();
                }
                wanted = wanted.max((f64::from(lines) * style.size * 1.3636 * 4.0).ceil() / 4.0);
            }
            let wanted = wanted.min(409.0);
            let new = (wanted > s.default_height).then_some(wanted);
            if new != info.height {
                changes.push((
                    *r,
                    crate::sheet::RowInfo {
                        height: new,
                        ..info
                    },
                ));
            }
        }
        let changed = !changes.is_empty();
        for (r, info) in changes {
            self.sheet_mut(sheet)?.row_info.insert(r, info);
        }
        Ok(changed)
    }

    fn format(&mut self, sheet: usize, area: Area, patch: &StylePatch) -> Result<()> {
        self.sheet_mut(sheet)?;
        let mut memo: HashMap<(u32, [bool; 4]), u32> = HashMap::new();
        let mut styled = |book: &mut Self, old: u32, edges: [bool; 4]| {
            *memo.entry((old, edges)).or_insert_with(|| {
                let mut style = book.style(old).clone();
                patch.apply(&mut style, edges);
                book.intern(style)
            })
        };
        let edges = |r: u32, c: u32| [r == area.r1, c == area.c2, r == area.r2, c == area.c1];
        let (whole_cols, whole_rows) = (area.rows() == MAX_ROWS, area.cols() == MAX_COLS);
        if whole_cols || whole_rows {
            // Existing cells change one by one; the rest follow the row or column setting.
            let mut places = Vec::new();
            self.state.sheets[sheet].each(area, |r, c, cell| places.push((r, c, cell.style)));
            for (r, c, old) in places {
                let new = styled(self, old, edges(r, c));
                self.sheet_mut(sheet)?.change(r, c, |cell| cell.style = new);
            }
            if whole_cols {
                for c in area.c1..=area.c2 {
                    let old = self.state.sheets[sheet]
                        .col_info(c)
                        .and_then(|i| i.style)
                        .unwrap_or(0);
                    let new = styled(self, old, [false, c == area.c2, false, c == area.c1]);
                    self.sheet_mut(sheet)?
                        .change_cols(c, c, |i| i.style = Some(new));
                    if c - area.c1 > 1000 {
                        break;
                    }
                }
                // Rows with their own style win over columns, so their crossings need cells.
                let rows: Vec<(u32, u32)> = self.state.sheets[sheet]
                    .row_info
                    .iter()
                    .filter_map(|(r, i)| Some((*r, i.style?)))
                    .collect();
                for (r, old) in rows.into_iter().take(10_000) {
                    for c in area.c1..=area.c2.min(area.c1 + 100) {
                        if self.cell(sheet, r, c).is_none() {
                            let new = styled(self, old, edges(r, c));
                            self.sheet_mut(sheet)?.change(r, c, |cell| cell.style = new);
                        }
                    }
                }
            } else {
                for r in area.r1..=area.r2 {
                    let mut info = self.state.sheets[sheet]
                        .row_info
                        .get(&r)
                        .copied()
                        .unwrap_or_default();
                    info.style = Some(styled(
                        self,
                        info.style.unwrap_or(0),
                        [r == area.r1, false, r == area.r2, false],
                    ));
                    self.sheet_mut(sheet)?.row_info.insert(r, info);
                }
            }
            return Ok(());
        }
        limit(area)?;
        for r in area.r1..=area.r2 {
            for c in area.c1..=area.c2 {
                let old = self.state.sheets[sheet].style_at(r, c);
                let new = styled(self, old, edges(r, c));
                if new != old {
                    self.sheet_mut(sheet)?.change(r, c, |cell| cell.style = new);
                }
            }
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments, reason = "mirrors the edit")]
    fn paste(
        &mut self,
        sheet: usize,
        at: (u32, u32),
        from_sheet: usize,
        from: Area,
        mode: PasteMode,
        cut: bool,
        into: Option<Area>,
    ) -> Result<Area> {
        self.sheet_mut(sheet)?;
        let source = self
            .state
            .sheets
            .get(from_sheet)
            .cloned()
            .ok_or_else(|| Error::invalid("The copied sheet no longer exists."))?;
        // Whole rows and columns are limited to what they hold.
        let from = Area {
            r2: from.r2.min(source.last_row().max(from.r1 + 1) - 1),
            c2: from.c2.min(source.width_used.max(from.c1 + 1) - 1),
            ..from
        };
        limit(from)?;
        // A selection that is a multiple of the copied size is filled with copies.
        let (mut down, mut across) = (1, 1);
        if let Some(into) = into.filter(|_| !cut)
            && into.rows().is_multiple_of(from.rows())
            && into.cols().is_multiple_of(from.cols())
        {
            (down, across) = (into.rows() / from.rows(), into.cols() / from.cols());
        }
        let target = Area {
            r1: at.0,
            c1: at.1,
            r2: at.0.saturating_add(from.rows() * down - 1),
            c2: at.1.saturating_add(from.cols() * across - 1),
        };
        check(target).map_err(|_| Error::invalid("The pasted cells do not fit on the sheet."))?;
        limit(target)?;
        let mut copied = Vec::new();
        for r in 0..from.rows() {
            for c in 0..from.cols() {
                let cell = source
                    .cell(from.r1 + r, from.c1 + c)
                    .cloned()
                    .unwrap_or_else(|| Cell {
                        style: source.style_at(from.r1 + r, from.c1 + c),
                        ..Cell::default()
                    });
                copied.push((r, c, cell));
            }
        }
        if cut {
            let s = self.sheet_mut(from_sheet)?;
            for (r, c, _) in &copied {
                s.set(from.r1 + r, from.c1 + c, Cell::default());
            }
            let merges = s
                .merges
                .iter()
                .copied()
                .filter(|m| !from.encloses(m))
                .collect();
            s.merges = Arc::new(merges);
        }
        for (dr, dc) in (0..down).flat_map(|r| (0..across).map(move |c| (r, c))) {
            let (row, col) = (at.0 + dr * from.rows(), at.1 + dc * from.cols());
            let (by_rows, by_cols) = (
                i64::from(row) - i64::from(from.r1),
                i64::from(col) - i64::from(from.c1),
            );
            let s = self.sheet_mut(sheet)?;
            for (r, c, cell) in &copied {
                let mut cell = cell.clone();
                // A moved formula keeps its references; a copied one follows its new place.
                if let Some(formula) = cell
                    .formula
                    .as_ref()
                    .filter(|_| !cut && mode != PasteMode::Values)
                {
                    if formula.is_calculated() {
                        let text = refs::translate(&formula.text, by_rows, by_cols);
                        cell.formula = Some(reparse(formula, &text));
                    } else {
                        // Its result would be wrong in another place.
                        cell.formula = None;
                    }
                }
                let (r, c) = (row + r, col + c);
                match mode {
                    PasteMode::All => s.set(r, c, cell),
                    PasteMode::Formats => s.change(r, c, |old| old.style = cell.style),
                    PasteMode::Values => s.change(r, c, |old| {
                        *old = Cell {
                            value: cell.value,
                            style: old.style,
                            ..Cell::default()
                        };
                    }),
                    PasteMode::Formulas => s.change(r, c, |old| {
                        *old = Cell {
                            style: old.style,
                            ..cell
                        }
                    }),
                }
            }
            if mode == PasteMode::All {
                let place = Area {
                    r1: row,
                    c1: col,
                    r2: row + from.rows() - 1,
                    c2: col + from.cols() - 1,
                };
                let mut merges = (*s.merges).clone();
                merges.retain(|m| m.intersect(&place).is_none());
                merges.extend(
                    source
                        .merges
                        .iter()
                        .filter(|m| from.encloses(m))
                        .map(|m| Area {
                            r1: m.r1 - from.r1 + row,
                            r2: m.r2 - from.r1 + row,
                            c1: m.c1 - from.c1 + col,
                            c2: m.c2 - from.c1 + col,
                        }),
                );
                s.merges = Arc::new(merges);
            }
        }
        if cut {
            // Formulas that pointed to the moved cells follow them.
            let (old, new) = (source.name.clone(), self.state.sheets[sheet].name.clone());
            let (dr, dc) = (
                i64::from(at.0) - i64::from(from.r1),
                i64::from(at.1) - i64::from(from.c1),
            );
            self.rewrite_all(&|own, text| {
                refs::rewrite(text, &mut |r| {
                    if !refs::same_name(r.sheet.as_deref().unwrap_or(own), &old)
                        || !from.encloses(&r.area())
                    {
                        return None;
                    }
                    let end = |e: refs::End| refs::End {
                        row: e.row.map(|(v, f)| ((i64::from(v) + dr) as u32, f)),
                        col: e.col.map(|(v, f)| ((i64::from(v) + dc) as u32, f)),
                    };
                    let sheet = if refs::same_name(own, &new) {
                        None
                    } else {
                        Some(new.clone())
                    };
                    Some(
                        refs::RefText {
                            sheet,
                            first: end(r.first),
                            last: r.last.map(end),
                        }
                        .to_string(),
                    )
                })
            });
        }
        Ok(target)
    }

    /// Continues a pattern: numbers step on, texts with a number at the end count up,
    /// formulas follow and everything else repeats.
    fn fill(&mut self, sheet: usize, from: Area, to: Area) -> Result<()> {
        limit(to)?;
        if !to.encloses(&from) || (to.rows() != from.rows() && to.cols() != from.cols()) {
            return Err(Error::invalid("Fill in one direction at a time."));
        }
        let vertical = to.rows() != from.rows();
        let (lanes, length) = if vertical {
            (from.cols(), from.rows())
        } else {
            (from.rows(), from.cols())
        };
        for lane in 0..lanes {
            let place = |i: i64| -> (u32, u32) {
                if vertical {
                    ((i64::from(from.r1) + i) as u32, from.c1 + lane)
                } else {
                    (from.r1 + lane, (i64::from(from.c1) + i) as u32)
                }
            };
            let source: Vec<Cell> = (0..length)
                .map(|i| {
                    let (r, c) = place(i64::from(i));
                    let s = &self.state.sheets[sheet];
                    s.cell(r, c).cloned().unwrap_or_else(|| Cell {
                        style: s.style_at(r, c),
                        ..Cell::default()
                    })
                })
                .collect();
            let series = Series::new(&source, self);
            let (first, last) = if vertical {
                (
                    i64::from(to.r1) - i64::from(from.r1),
                    i64::from(to.r2) - i64::from(from.r1),
                )
            } else {
                (
                    i64::from(to.c1) - i64::from(from.c1),
                    i64::from(to.c2) - i64::from(from.c1),
                )
            };
            for i in (first..=last).filter(|i| !(0..i64::from(length)).contains(i)) {
                let origin = i.rem_euclid(i64::from(length));
                let base = &source[origin as usize];
                let by = i - origin;
                let mut cell = base.clone();
                if let Some(formula) = &base.formula {
                    if formula.is_calculated() {
                        let (r, c) = if vertical { (by, 0) } else { (0, by) };
                        cell.formula =
                            Some(reparse(formula, &refs::translate(&formula.text, r, c)));
                    } else {
                        cell.formula = None;
                    }
                } else if let Some(value) = series.at(i, origin as usize, &source) {
                    cell.value = value;
                    cell.rich = None;
                }
                let (r, c) = place(i);
                self.sheet_mut(sheet)?.set(r, c, cell);
            }
        }
        Ok(())
    }

    fn sort(&mut self, sheet: usize, area: Area, keys: &[SortKey], header: bool) -> Result<()> {
        let s = self.sheet_mut(sheet)?;
        let mut area = Area {
            r2: area.r2.min(s.last_row().max(area.r1 + 1) - 1),
            ..area
        };
        if header {
            area.r1 += 1;
        }
        if area.r1 >= area.r2 || keys.is_empty() {
            return Err(Error::invalid("Select at least two rows of data to sort."));
        }
        if s.merges.iter().any(|m| m.intersect(&area).is_some()) {
            return Err(Error::invalid(
                "Merged cells cannot be sorted. Unmerge them first.",
            ));
        }
        let mut arrays = false;
        s.each(area, |_, _, c| {
            arrays |= c.formula.as_ref().is_some_and(|f| !f.is_calculated());
        });
        if arrays {
            return Err(Error::invalid(
                "The range has formulas NexOffice cannot calculate, so it cannot be sorted safely.",
            ));
        }
        let mut lines: Vec<(u32, Vec<(u32, Cell)>)> = (area.r1..=area.r2)
            .map(|r| {
                (
                    r,
                    s.rows
                        .get(&r)
                        .map(|l| l.between(area.c1, area.c2).to_vec())
                        .unwrap_or_default(),
                )
            })
            .collect();
        let value = |line: &[(u32, Cell)], col: u32| {
            line.iter()
                .find(|c| c.0 == col)
                .map_or(Value::Empty, |c| c.1.value.clone())
        };
        lines.sort_by(|a, b| {
            for key in keys {
                let (x, y) = (value(&a.1, key.col), value(&b.1, key.col));
                // Empty cells always go last.
                let order = match (x.is_empty(), y.is_empty()) {
                    (true, true) => std::cmp::Ordering::Equal,
                    (true, false) => return std::cmp::Ordering::Greater,
                    (false, true) => return std::cmp::Ordering::Less,
                    _ if key.descending => y.compare(&x),
                    _ => x.compare(&y),
                };
                if order.is_ne() {
                    return order;
                }
            }
            std::cmp::Ordering::Equal
        });
        for (offset, (old, cells)) in lines.into_iter().enumerate() {
            let row = area.r1 + offset as u32;
            let mut line: Row = s.rows.get(&row).map(|l| (**l).clone()).unwrap_or_default();
            line.0.retain(|c| c.0 < area.c1 || c.0 > area.c2);
            for (col, mut cell) in cells {
                if let Some(formula) = cell
                    .formula
                    .as_ref()
                    .filter(|f| f.is_calculated() && row != old)
                {
                    let text = refs::translate(&formula.text, i64::from(row) - i64::from(old), 0);
                    cell.formula = Some(reparse(formula, &text));
                }
                line.set(col, cell);
            }
            if line.0.is_empty() {
                s.rows.remove(&row);
            } else {
                s.rows.insert(row, Arc::new(line));
            }
        }
        if s.filter.is_some() {
            self.run_filter(sheet)?;
        }
        Ok(())
    }

    /// Hides the rows that do not pass the filter.
    fn run_filter(&mut self, sheet: usize) -> Result<()> {
        let s = &self.state.sheets[sheet];
        let mut filtered = imbl::OrdSet::new();
        if let Some(filter) = &s.filter {
            let tests: Vec<(u32, HashSet<String>)> = filter
                .columns
                .iter()
                .map(|(c, texts)| {
                    (
                        filter.area.c1 + c,
                        texts.iter().map(|t| t.to_lowercase()).collect(),
                    )
                })
                .collect();
            let last = filter.area.r2.min(s.last_row().max(1) - 1);
            for r in filter.area.r1 + 1..=last {
                let hidden = tests
                    .iter()
                    .any(|(c, texts)| !texts.contains(&self.shown(sheet, r, *c).to_lowercase()));
                // Conditions that are only kept still hide what they hid in the file.
                if hidden || (!filter.kept.is_empty() && s.filtered.contains(&r)) {
                    filtered.insert(r);
                }
            }
        }
        self.sheet_mut(sheet)?.filtered = filtered;
        Ok(())
    }

    /// Cells that contain a text, in reading order.
    pub fn find(&self, sheet: usize, text: &str, match_case: bool, whole: bool) -> Vec<(u32, u32)> {
        let mut out = Vec::new();
        let Some(s) = self.state.sheets.get(sheet).filter(|_| !text.is_empty()) else {
            return out;
        };
        let fold = |t: &str| {
            if match_case {
                t.to_owned()
            } else {
                t.to_lowercase()
            }
        };
        let wanted = fold(text);
        for (row, line) in &s.rows {
            for (col, cell) in &line.0 {
                if cell.value.is_empty() && cell.formula.is_none() {
                    continue;
                }
                let hit = |t: &str| {
                    if whole {
                        fold(t) == wanted
                    } else {
                        fold(t).contains(&wanted)
                    }
                };
                if hit(&self.input_text(sheet, *row, *col))
                    || (cell.formula.is_none() && hit(&self.shown(sheet, *row, *col)) && !whole)
                {
                    out.push((*row, *col));
                }
            }
        }
        out
    }

    /// Restores a state directly, for tests and loading.
    pub fn set_state(&mut self, state: State) {
        self.state = state;
        self.forget_graph();
    }
}

fn replace_text(text: &str, find: &str, with: &str, match_case: bool) -> String {
    if match_case {
        return text.replace(find, with);
    }
    let wanted: Vec<char> = find.to_lowercase().chars().collect();
    let chars: Vec<char> = text.chars().collect();
    let same = |a: char, b: char| a.to_lowercase().eq(std::iter::once(b)) || a == b;
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        let hit = !wanted.is_empty()
            && i + wanted.len() <= chars.len()
            && wanted
                .iter()
                .enumerate()
                .all(|(k, w)| same(chars[i + k], *w));
        if hit {
            out.push_str(with);
            i += wanted.len();
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    out
}

fn reparse(old: &Formula, text: &str) -> Arc<Formula> {
    let mut formula = if old.is_calculated() {
        Formula::parse(text).unwrap_or_else(|_| Formula::keep(text, Vec::new()))
    } else {
        Formula::keep(text, Vec::new())
    };
    formula.kept.clone_from(&old.kept);
    Arc::new(formula)
}

fn lines(rows: bool, first: u32, last: u32) -> Result<()> {
    if first <= last && last < Sheet::limit(rows) {
        Ok(())
    } else {
        Err(Error::invalid("The rows or columns are outside the sheet."))
    }
}

fn limit(area: Area) -> Result<()> {
    if u64::from(area.rows()) * u64::from(area.cols()) > MAX_CELLS {
        return Err(Error::invalid(
            "The selection is too large for this. Select fewer cells.",
        ));
    }
    Ok(())
}

fn check_chart(chart: &Chart) -> Result<()> {
    if chart.series.is_empty() {
        return Err(Error::invalid("Select cells with numbers for the chart."));
    }
    let valid = |t: &String| {
        matches!(
            crate::formula::parser::parse(t),
            Ok(Some(crate::formula::Expr::Ref(_)))
        )
    };
    let refs = chart
        .series
        .iter()
        .flat_map(|s| [Some(&s.values), s.categories.as_ref(), s.name_ref.as_ref()]);
    if refs.flatten().all(valid) {
        Ok(())
    } else {
        Err(Error::invalid(
            "A chart range is not valid. Use a form such as Sheet1!A1:A5.",
        ))
    }
}

enum Series {
    Repeat,
    Linear {
        start: f64,
        step: f64,
    },
    /// Text such as `Item 7`: prefix, digits' width, first number, step.
    Counted {
        prefix: String,
        width: usize,
        start: i64,
        step: i64,
    },
    /// Days or months.
    Named {
        names: Vec<String>,
        start: usize,
        step: usize,
    },
}

const DAYS: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];
const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

impl Series {
    fn new(cells: &[Cell], book: &Workbook) -> Self {
        if cells.iter().any(|c| c.formula.is_some()) {
            return Self::Repeat;
        }
        let numbers: Vec<f64> = cells
            .iter()
            .filter_map(|c| match c.value {
                Value::Number(n) => Some(n),
                _ => None,
            })
            .collect();
        if numbers.len() == cells.len() {
            if let [only] = numbers[..] {
                // A single date counts on; a single number repeats.
                let is_date = crate::numfmt::is_date(&book.style(cells[0].style).format);
                return if is_date {
                    Self::Linear {
                        start: only,
                        step: 1.0,
                    }
                } else {
                    Self::Repeat
                };
            }
            let step = (numbers[numbers.len() - 1] - numbers[0]) / (numbers.len() - 1) as f64;
            let tolerance = step.abs().max(1.0) * 1e-9;
            let even = numbers
                .windows(2)
                .all(|w| (w[1] - w[0] - step).abs() < tolerance);
            return if even {
                Self::Linear {
                    start: numbers[0],
                    step,
                }
            } else {
                Self::Repeat
            };
        }
        let texts: Vec<&str> = cells
            .iter()
            .filter_map(|c| match &c.value {
                Value::Text(t) => Some(&**t),
                _ => None,
            })
            .collect();
        if texts.len() != cells.len() || texts.is_empty() {
            return Self::Repeat;
        }
        for names in [&DAYS[..], &MONTHS[..]] {
            for short in [false, true] {
                let list: Vec<String> = names
                    .iter()
                    .map(|n| if short { n[..3].into() } else { (*n).into() })
                    .collect();
                let at: Option<Vec<usize>> = texts
                    .iter()
                    .map(|t| list.iter().position(|n| n.eq_ignore_ascii_case(t)))
                    .collect();
                if let Some(at) = at {
                    let step = at
                        .get(1)
                        .map_or(1, |second| (second + list.len() - at[0]) % list.len());
                    return Self::Named {
                        names: list,
                        start: at[0],
                        step,
                    };
                }
            }
        }
        let split = |t: &str| -> Option<(String, String)> {
            let digits = t.chars().rev().take_while(char::is_ascii_digit).count();
            (digits > 0 && digits <= 15).then(|| {
                (
                    t[..t.len() - digits].to_owned(),
                    t[t.len() - digits..].to_owned(),
                )
            })
        };
        let Some(parts) = texts.iter().map(|t| split(t)).collect::<Option<Vec<_>>>() else {
            return Self::Repeat;
        };
        if parts.iter().any(|p| p.0 != parts[0].0) {
            return Self::Repeat;
        }
        let numbers: Vec<i64> = parts.iter().filter_map(|p| p.1.parse().ok()).collect();
        let step = numbers.get(1).map_or(1, |second| second - numbers[0]);
        let width = if parts[0].1.starts_with('0') {
            parts[0].1.len()
        } else {
            0
        };
        Self::Counted {
            prefix: parts[0].0.clone(),
            width,
            start: numbers[0],
            step,
        }
    }

    fn at(&self, index: i64, origin: usize, source: &[Cell]) -> Option<Value> {
        Some(match self {
            Self::Repeat => source[origin].value.clone(),
            Self::Linear { start, step } => {
                // Rounding hides the noise of steps such as 0.1.
                let n = start + step * index as f64;
                Value::Number(format!("{n:.12e}").parse().unwrap_or(n))
            }
            Self::Counted {
                prefix,
                width,
                start,
                step,
            } => Value::text(format!("{prefix}{:0width$}", (start + step * index).abs())),
            Self::Named { names, start, step } => {
                let at = (*start as i64 + *step as i64 * index).rem_euclid(names.len() as i64);
                Value::text(names[at as usize].as_str())
            }
        })
    }
}
