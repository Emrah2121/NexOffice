use std::collections::HashMap;
use std::sync::Arc;

use nex_core::opc::{Relationships, resolve};
use nex_core::xml::{Element, Token, XmlReader};
use nex_core::{Error, MediaStore, Package, Result};

use super::styles::{self, Theme};
use super::{decode_text, drawing, strip_prefixes};
use crate::address::{Area, MAX_COLS, MAX_ROWS, parse_cell};
use crate::formula::{Formula, refs};
use crate::sheet::{Cell, ColInfo, Filter, Outline, Rich, Row, RowInfo, Sheet, Visibility};
use crate::value::{ErrorKind, Value};
use crate::workbook::{Dirty, Loaded, Name, Workbook};

const MAX_CELLS: usize = 10_000_000;

type Strings = Vec<(Arc<str>, Option<Arc<Rich>>)>;

fn flag(e: &Element, name: &str) -> bool {
    matches!(e.attr(name), Some("1" | "true"))
}

fn number(e: &Element, name: &str) -> Option<u32> {
    e.attr(name)?.trim().parse().ok()
}

pub fn read(package: &Package, media: &mut MediaStore) -> Result<Loaded> {
    let main = package.main_part()?;
    let root = package.read_xml(&main)?;
    if root.name != "workbook" {
        return Err(Error::malformed("the file is not a workbook"));
    }
    let rels = package.relationships(&main)?;
    let part_of = |kind: &str| {
        rels.of_kind(kind)
            .map(|r| resolve(&main, &r.target))
            .filter(|p| package.contains(p))
    };
    let mut warnings = Vec::new();
    let theme = match part_of("theme") {
        Some(part) => Theme::read(&package.read_xml(&part)?),
        None => Theme::default(),
    };
    let mut book = Workbook::default();
    book.styles = match part_of("styles") {
        Some(part) => styles::read(&package.read_xml(&part)?, &theme),
        None => vec![crate::style::Style::default()],
    };
    book.date1904 = root
        .child("workbookPr")
        .is_some_and(|e| flag(e, "date1904"));
    book.file_styles = book.styles.len();
    let strings = match part_of("sharedStrings") {
        Some(part) => read_strings(&package.read_text(&part)?)?,
        None => Vec::new(),
    };

    let mut next_object = 1;
    let mut kept_formulas = 0;
    for e in root.child("sheets").iter().flat_map(|s| s.elements()) {
        let (Some(name), Some(id)) = (e.attr("name"), number(e, "sheetId")) else {
            continue;
        };
        let Some(rel) = e.attr("r:id").and_then(|id| rels.get(id)) else {
            return Err(Error::malformed(format!("the sheet \"{name}\" is missing")));
        };
        let part = resolve(&main, &rel.target);
        let mut sheet = Sheet::new(id, name);
        sheet.visibility = match e.attr("state") {
            Some("hidden") => Visibility::Hidden,
            Some("veryHidden") => Visibility::VeryHidden,
            _ => Visibility::Visible,
        };
        sheet.part = Some(part.as_str().into());
        if rel.kind.ends_with("/worksheet") {
            read_sheet(
                &package.read_text(&part)?,
                &mut sheet,
                &strings,
                book.styles.len(),
                &mut kept_formulas,
            )?;
            let sheet_rels = package.relationships(&part)?;
            sheet.has_tables = sheet_rels
                .items
                .iter()
                .any(|r| r.kind.ends_with("/table") || r.kind.ends_with("/pivotTable"));
            read_objects(
                package,
                &part,
                &sheet_rels,
                &mut sheet,
                &theme,
                media,
                &mut next_object,
                &mut warnings,
            )?;
            if sheet.extras.iter().any(|e| e.name == "sheetProtection") {
                warnings.push(format!(
                    "\"{name}\" is protected against changes. NexOffice keeps the protection for other programs but does not enforce it."
                ));
            }
        } else {
            sheet.foreign = true;
            warnings.push(format!(
                "\"{name}\" is not an ordinary sheet. It is kept, but cannot be shown."
            ));
        }
        book.state.sheets.push(Arc::new(sheet));
    }
    if !book.state.sheets.iter().any(|s| s.is_visible()) {
        return Err(Error::malformed(
            "the workbook has no sheet that can be shown",
        ));
    }
    book.next_id = book.state.sheets.iter().map(|s| s.id).max().unwrap_or(0);
    let active = root
        .path(&["bookViews", "workbookView"])
        .and_then(|e| number(e, "activeTab"))
        .unwrap_or(0) as usize;
    let visible = |i: &usize| book.state.sheets.get(*i).is_some_and(|s| s.is_visible());
    book.state.active = Some(active)
        .filter(visible)
        .or_else(|| (0..book.state.sheets.len()).find(visible))
        .unwrap_or(0);

    let mut names = Vec::new();
    for e in root.child("definedNames").iter().flat_map(|n| n.elements()) {
        let Some(name) = e.attr("name") else { continue };
        let text = e.text_content();
        let sheet = number(e, "localSheetId")
            .and_then(|i| book.state.sheets.get(i as usize))
            .map(|s| s.id);
        names.push(Name {
            name: name.into(),
            sheet,
            formula: Arc::new(parse_formula(&text, Vec::new())),
            hidden: flag(e, "hidden"),
            kept: e
                .attrs
                .iter()
                .filter(|(n, _)| !matches!(n.as_str(), "name" | "localSheetId" | "hidden"))
                .cloned()
                .collect(),
        });
    }
    book.state.names = Arc::new(names);

    if kept_formulas > 0 {
        warnings.push(format!(
            "{kept_formulas} formula(s) use functions NexOffice cannot calculate. They keep the last result from the file and are saved unchanged."
        ));
    }
    book.loaded = book.state.sheets.clone();
    // Files from other programs have results already. Only what is missing or depends on the
    // time is calculated, so an untouched file stays untouched.
    let missing = book.formulas_without_result();
    book.recalculate(&Dirty::Cells(missing));
    Ok(Loaded { book, warnings })
}

/// Parses a formula from a file. What cannot be calculated keeps its exact text.
fn parse_formula(text: &str, kept: Vec<(String, String)>) -> Formula {
    let text = text.trim().trim_start_matches('=');
    if kept.is_empty()
        && let Ok(formula) = Formula::parse(&strip_prefixes(text))
        && formula.is_calculated()
    {
        return formula;
    }
    Formula::keep(text, kept)
}

fn read_strings(text: &str) -> Result<Strings> {
    let mut reader = XmlReader::new(text);
    let mut out = Vec::new();
    loop {
        match reader.next_token()? {
            Token::Open { element, empty } if element.name == "si" => {
                let si = reader.finish(element, empty)?;
                out.push(string_item(&si));
            }
            Token::Open { element, empty } if element.name != "sst" => {
                reader.skip(empty)?;
                drop(element);
            }
            Token::End => return Ok(out),
            _ => {}
        }
    }
}

/// The plain text of a string, and the element itself when it has formatting.
fn string_item(si: &Element) -> (Arc<str>, Option<Arc<Rich>>) {
    let mut text = String::new();
    let mut rich = false;
    for e in si.elements() {
        match e.name.as_str() {
            "t" => text.push_str(&e.text_content()),
            "r" => {
                rich = true;
                text.push_str(&e.child("t").map(Element::text_content).unwrap_or_default());
            }
            // Reading aids for East Asian text.
            _ => rich = true,
        }
    }
    let rich = rich.then(|| {
        let mut si = si.clone();
        si.name = "si".into();
        Arc::new(Rich::Text(si.to_xml()))
    });
    (decode_text(&text).into(), rich)
}

/// Formulas that other cells share, by their index.
type Shared = HashMap<String, (String, u32, u32)>;

fn read_sheet(
    text: &str,
    sheet: &mut Sheet,
    strings: &Strings,
    styles: usize,
    kept: &mut usize,
) -> Result<()> {
    let mut reader = XmlReader::new(text);
    let mut extras = Vec::new();
    let mut hidden_rows = Vec::new();
    loop {
        let (element, empty) = match reader.next_token()? {
            Token::Open { element, empty } => (element, empty),
            Token::End => break,
            _ => continue,
        };
        match element.name.as_str() {
            "worksheet" => sheet.attrs = Arc::new(element.attrs),
            "dimension" => reader.skip(empty)?,
            "sheetData" => {
                if !empty {
                    read_rows(&mut reader, sheet, strings, styles, kept, &mut hidden_rows)?;
                }
            }
            "cols" => {
                for c in reader.finish(element, empty)?.elements() {
                    read_col(c, sheet, styles);
                }
                sheet.cols.sort_by_key(|c| c.first);
                // Overlapping spans would break the lookup.
                let mut end = None;
                sheet.cols.retain(|c| {
                    let ok = end.is_none_or(|e| c.first > e);
                    if ok {
                        end = Some(c.last);
                    }
                    ok
                });
            }
            "mergeCells" => {
                let areas: Vec<Area> = reader
                    .finish(element, empty)?
                    .elements()
                    .filter_map(|m| Area::parse(m.attr("ref")?))
                    .collect();
                sheet.merges = Arc::new(areas);
            }
            "autoFilter" => {
                sheet.filter = read_filter(&reader.finish(element, empty)?).map(Arc::new)
            }
            "sheetViews" => {
                let e = reader.finish(element, empty)?;
                if let Some(view) = e.child("sheetView") {
                    sheet.grid_lines = !matches!(view.attr("showGridLines"), Some("0" | "false"));
                    if let Some(pane) = view.child("pane")
                        && matches!(pane.attr("state"), Some("frozen" | "frozenSplit"))
                    {
                        let split = |n: &str| pane.attr_f64(n).unwrap_or(0.0).max(0.0) as u32;
                        sheet.freeze = (split("ySplit"), split("xSplit"));
                    }
                }
                extras.push(e);
            }
            "sheetFormatPr" => {
                let e = reader.finish(element, empty)?;
                if let Some(h) = e.attr_f64("defaultRowHeight").filter(|h| *h > 0.0) {
                    sheet.default_height = h;
                }
                if let Some(w) = e.attr_f64("defaultColWidth").filter(|w| *w > 0.0) {
                    sheet.default_width = w;
                }
                extras.push(e);
            }
            _ => extras.push(reader.finish(element, empty)?),
        }
    }
    // Rows that a filter hides come back when it is cleared; others stay hidden.
    let filter = sheet
        .filter
        .as_ref()
        .filter(|f| !f.columns.is_empty() || !f.kept.is_empty())
        .map(|f| f.area);
    for row in hidden_rows {
        if filter.is_some_and(|a| row > a.r1 && row <= a.r2) {
            sheet.filtered.insert(row);
        } else {
            let info = sheet.row_info.entry(row).or_default();
            info.hidden = true;
        }
    }
    sheet.extras = Arc::new(extras);
    Ok(())
}

fn read_col(c: &Element, sheet: &mut Sheet, styles: usize) {
    let (Some(first), Some(last)) = (number(c, "min"), number(c, "max")) else {
        return;
    };
    if first == 0 || last < first || first > MAX_COLS {
        return;
    }
    let info = ColInfo {
        first: first - 1,
        last: last.min(MAX_COLS) - 1,
        width: c
            .attr_f64("width")
            .filter(|w| *w > 0.0 && (flag(c, "customWidth") || *w != sheet.default_width)),
        hidden: flag(c, "hidden"),
        style: number(c, "style").filter(|s| (*s as usize) < styles && *s > 0),
        outline: outline(c),
    };
    sheet.cols.push(info);
}

fn outline(e: &Element) -> Outline {
    Outline {
        level: number(e, "outlineLevel").unwrap_or(0).min(7) as u8,
        collapsed: flag(e, "collapsed"),
    }
}

fn read_filter(e: &Element) -> Option<Filter> {
    let area = Area::parse(e.attr("ref")?)?;
    let (mut columns, mut kept) = (Vec::new(), Vec::new());
    for column in e.elements().filter(|c| c.name == "filterColumn") {
        let filters = column
            .child("filters")
            .filter(|f| f.elements().all(|x| x.name == "filter"));
        match (number(column, "colId"), filters) {
            (Some(id), Some(filters)) => {
                let mut texts: Vec<String> = filters
                    .elements()
                    .filter_map(|f| f.attr("val"))
                    .map(str::to_owned)
                    .collect();
                if flag(filters, "blank") {
                    texts.push(String::new());
                }
                columns.push((id, texts));
            }
            _ => kept.push(column.clone()),
        }
    }
    Some(Filter {
        area,
        columns,
        kept,
    })
}

fn read_rows(
    reader: &mut XmlReader,
    sheet: &mut Sheet,
    strings: &Strings,
    styles: usize,
    kept: &mut usize,
    hidden: &mut Vec<u32>,
) -> Result<()> {
    let mut shared = Shared::new();
    let mut row = 0u32;
    let mut next_row = 0u32;
    let mut line = Row::default();
    let mut cells = 0;
    loop {
        match reader.next_token()? {
            Token::Open { element: e, empty } if e.name == "row" => {
                row = match number(&e, "r") {
                    Some(r) if r >= 1 => r - 1,
                    _ => next_row,
                };
                if row >= MAX_ROWS {
                    return Err(Error::malformed("a row is outside the sheet"));
                }
                next_row = row + 1;
                let custom = flag(&e, "customHeight");
                let info = RowInfo {
                    height: e
                        .attr_f64("ht")
                        .filter(|h| *h > 0.0 && (custom || *h != sheet.default_height)),
                    custom,
                    hidden: false,
                    style: number(&e, "s")
                        .filter(|s| flag(&e, "customFormat") && (*s as usize) < styles),
                    outline: outline(&e),
                };
                if info != RowInfo::default() {
                    sheet.row_info.insert(row, info);
                }
                if flag(&e, "hidden") {
                    hidden.push(row);
                }
                if empty {
                    continue;
                }
            }
            Token::Open { element: e, empty } if e.name == "c" => {
                let next_col = line.0.last().map_or(0, |c| c.0 + 1);
                let col = e
                    .attr("r")
                    .and_then(parse_cell)
                    .map_or(next_col, |(_, c)| c);
                if col >= MAX_COLS {
                    return Err(Error::malformed("a cell is outside the sheet"));
                }
                let e = reader.finish(e, empty)?;
                let cell = read_cell(&e, row, col, strings, styles, &mut shared, kept);
                cells += 1;
                if cells > MAX_CELLS {
                    return Err(Error::TooLarge(
                        "a sheet has more than 10 million cells".into(),
                    ));
                }
                line.set(col, cell);
            }
            Token::Open { empty, .. } => reader.skip(empty)?,
            Token::Close(name) if name == "row" => {
                if let Some((last, _)) = line.0.last() {
                    sheet.width_used = sheet.width_used.max(last + 1);
                    line.0.shrink_to_fit();
                    sheet.rows.insert(row, Arc::new(std::mem::take(&mut line)));
                }
            }
            Token::Close(name) if name == "sheetData" => return Ok(()),
            Token::End => return Err(Error::malformed("the sheet ends unexpectedly")),
            _ => {}
        }
    }
}

fn read_cell(
    e: &Element,
    row: u32,
    col: u32,
    strings: &Strings,
    styles: usize,
    shared: &mut Shared,
    kept: &mut usize,
) -> Cell {
    let mut cell = Cell {
        style: number(e, "s")
            .filter(|s| (*s as usize) < styles)
            .unwrap_or(0),
        ..Cell::default()
    };
    let v = e.child("v").map(Element::text_content);
    match (e.attr("t").unwrap_or("n"), v) {
        ("s", Some(v)) => {
            if let Some((text, rich)) = v.trim().parse::<usize>().ok().and_then(|i| strings.get(i))
            {
                cell.value = Value::Text(text.clone());
                cell.rich.clone_from(rich);
            }
        }
        ("inlineStr", _) => {
            if let Some(is) = e.child("is") {
                let (text, rich) = string_item(is);
                (cell.value, cell.rich) = (Value::Text(text), rich);
            }
        }
        ("str", Some(v)) => cell.value = Value::text(decode_text(&v)),
        ("b", Some(v)) => cell.value = Value::Bool(matches!(v.trim(), "1" | "true")),
        ("e", Some(v)) => {
            cell.value = Value::Error(ErrorKind::parse(&v).unwrap_or(ErrorKind::Value))
        }
        ("d", Some(v)) => {
            cell.value = match crate::input::parse(v.trim_end_matches('Z')) {
                (n @ Value::Number(_), _) => n,
                _ => Value::text(v),
            };
        }
        (_, Some(v)) => {
            cell.value = match v.trim().parse::<f64>() {
                Ok(n) if n.is_finite() => Value::Number(n),
                _ if v.is_empty() => Value::Empty,
                _ => Value::text(v),
            };
        }
        (_, None) => {}
    }
    if let Some(vm) = e.attr("vm") {
        cell.rich = Some(Arc::new(Rich::Value(vm.to_owned())));
    }
    if let Some(f) = e.child("f") {
        let formula = read_formula(e, f, row, col, shared);
        *kept += usize::from(formula.as_ref().is_some_and(|f| !f.is_calculated()));
        cell.formula = formula.map(Arc::new);
    }
    cell
}

fn read_formula(
    c: &Element,
    f: &Element,
    row: u32,
    col: u32,
    shared: &mut Shared,
) -> Option<Formula> {
    let text = f.text_content();
    match f.attr("t") {
        Some("shared") => {
            let index = f.attr("si")?.to_owned();
            if text.is_empty() {
                let (text, r, k) = shared.get(&index)?;
                let moved = refs::translate(
                    text,
                    i64::from(row) - i64::from(*r),
                    i64::from(col) - i64::from(*k),
                );
                return Some(parse_formula(&moved, Vec::new()));
            }
            shared.insert(index, (text.clone(), row, col));
            Some(parse_formula(&text, Vec::new()))
        }
        Some("array" | "dataTable") => {
            let mut kept = f.attrs.clone();
            if let Some(cm) = c.attr("cm") {
                kept.push(("cm".into(), cm.into()));
            }
            Some(parse_formula(&text, kept))
        }
        _ if text.trim().is_empty() => None,
        _ => Some(parse_formula(&text, Vec::new())),
    }
}

#[allow(clippy::too_many_arguments, reason = "one step of reading a sheet")]
fn read_objects(
    package: &Package,
    part: &str,
    rels: &Relationships,
    sheet: &mut Sheet,
    theme: &Theme,
    media: &mut MediaStore,
    next: &mut u32,
    warnings: &mut Vec<String>,
) -> Result<()> {
    let id = sheet
        .extras
        .iter()
        .find(|e| e.name == "drawing")
        .and_then(|e| e.attr("r:id"));
    let Some(target) = id
        .and_then(|id| rels.get(id))
        .map(|r| resolve(part, &r.target))
    else {
        return Ok(());
    };
    if !package.contains(&target) {
        return Ok(());
    }
    sheet.objects = drawing::read(package, &target, sheet, theme, media, next)?;
    let hidden = sheet
        .objects
        .iter()
        .filter(|o| matches!(o.body, crate::chart::Body::Other(_)))
        .count();
    if hidden > 0 {
        warnings.push(format!(
            "\"{}\" has {hidden} shape(s) or object(s) that are shown as placeholders and kept when you save.",
            sheet.name
        ));
    }
    Ok(())
}
