//! OpenDocument spreadsheets. Values, formulas, cell formats, sizes and merged cells are
//! exchanged; everything else is reported as lost, because these files are rebuilt.

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::sync::Arc;

use nex_core::xml::{DECLARATION, Element, Token, XmlReader, escape, escape_into, number};
use nex_core::{Error, Package, Result};

use crate::address::{Area, MAX_COLS, MAX_ROWS};
use crate::formula::{Formula, refs};
use crate::numfmt::{self, Part};
use crate::sheet::{Cell, RowInfo, Sheet, Visibility};
use crate::style::{Border, Color, HAlign, LineStyle, Style, VAlign};
use crate::value::{ErrorKind, Value};
use crate::workbook::{Dirty, Loaded, Workbook};

const MIME: &str = "application/vnd.oasis.opendocument.spreadsheet";
const MAX_CELLS: usize = 10_000_000;

/// A length such as `2.5cm`, in points.
fn points(text: &str) -> Option<f64> {
    let split = text.find(|c: char| c.is_ascii_alphabetic())?;
    let n = number(&text[..split])?;
    Some(match &text[split..] {
        "pt" => n,
        "cm" => n * 72.0 / 2.54,
        "mm" => n * 72.0 / 25.4,
        "in" => n * 72.0,
        "pc" => n * 12.0,
        "px" => n * 0.75,
        _ => return None,
    })
}

/// Column widths are in characters of 7 pixels.
const POINTS_PER_CHAR: f64 = 5.25;

// ---------------------------------------------------------------- formulas

/// `of:=SUM([.A1:.B2];[$Other.C3])` to `SUM(A1:B2,$Other!C3)`.
fn formula_from(text: &str) -> String {
    let text = text
        .strip_prefix("of:")
        .or_else(|| text.strip_prefix("oooc:"))
        .unwrap_or(text);
    let text = text.strip_prefix('=').unwrap_or(text);
    let mut out = String::with_capacity(text.len());
    let (mut quoted, mut braces) = (false, 0);
    let mut chars = text.char_indices();
    while let Some((i, c)) = chars.next() {
        match c {
            '"' => {
                quoted = !quoted;
                out.push(c);
            }
            _ if quoted => out.push(c),
            '[' => {
                let Some(length) = text[i..].find(']') else {
                    out.push(c);
                    continue;
                };
                out.push_str(&reference_from(&text[i + 1..i + length]));
                for (j, _) in chars.by_ref() {
                    if j == i + length {
                        break;
                    }
                }
            }
            '{' => {
                braces += 1;
                out.push(c);
            }
            '}' => {
                braces -= 1;
                out.push(c);
            }
            ';' => out.push(','),
            '|' if braces > 0 => out.push(';'),
            _ => out.push(c),
        }
    }
    out
}

fn reference_from(text: &str) -> String {
    let (first, last) = match split_unquoted(text, ':') {
        Some((a, b)) => (a, Some(b)),
        None => (text, None),
    };
    let part = |t: &str| -> (Option<String>, String) {
        match rsplit_unquoted(t, '.') {
            Some((sheet, cell)) => {
                let name = sheet.trim_start_matches('$');
                let name = name
                    .strip_prefix('\'')
                    .and_then(|n| n.strip_suffix('\''))
                    .unwrap_or(name);
                let name = name.replace("''", "'");
                ((!name.is_empty()).then_some(name), cell.to_owned())
            }
            None => (None, t.to_owned()),
        }
    };
    let (sheet, first) = part(first);
    let mut out = String::new();
    if let Some(sheet) = sheet {
        let _ = write!(out, "{}!", refs::quote_sheet(&sheet));
    }
    out.push_str(&first);
    if let Some(last) = last {
        let _ = write!(out, ":{}", part(last).1);
    }
    out
}

fn split_unquoted(text: &str, wanted: char) -> Option<(&str, &str)> {
    let mut quoted = false;
    for (i, c) in text.char_indices() {
        if c == '\'' {
            quoted = !quoted;
        } else if c == wanted && !quoted {
            return Some((&text[..i], &text[i + 1..]));
        }
    }
    None
}

fn rsplit_unquoted(text: &str, wanted: char) -> Option<(&str, &str)> {
    let mut quoted = false;
    let mut found = None;
    for (i, c) in text.char_indices() {
        if c == '\'' {
            quoted = !quoted;
        } else if c == wanted && !quoted {
            found = Some(i);
        }
    }
    found.map(|i| (&text[..i], &text[i + 1..]))
}

fn formula_to(text: &str) -> String {
    let mut separated = String::with_capacity(text.len());
    let (mut quoted, mut name, mut braces) = (false, false, 0);
    for c in text.chars() {
        match c {
            '"' if !name => quoted = !quoted,
            '\'' if !quoted => name = !name,
            _ if quoted || name => {}
            '{' => braces += 1,
            '}' => braces -= 1,
            ',' => {
                separated.push(';');
                continue;
            }
            ';' if braces > 0 => {
                separated.push('|');
                continue;
            }
            _ => {}
        }
        separated.push(c);
    }
    let body = refs::rewrite(&separated, &mut |r| {
        let end = |e: refs::End| {
            refs::RefText {
                sheet: None,
                first: e,
                last: None,
            }
            .to_string()
        };
        let sheet = r
            .sheet
            .as_ref()
            .map(|s| format!("${}", refs::quote_sheet(s)))
            .unwrap_or_default();
        Some(match r.last {
            None => format!("[{sheet}.{}]", end(r.first)),
            Some(last) => format!("[{sheet}.{}:.{}]", end(r.first), end(last)),
        })
    });
    format!("of:={body}")
}

// ---------------------------------------------------------------- reading

#[derive(Default)]
struct Sheets {
    cells: HashMap<String, Style>,
    widths: HashMap<String, f64>,
    heights: HashMap<String, f64>,
    hidden_tables: Vec<String>,
}

fn format_code(e: &Element) -> String {
    let mut out = String::new();
    let quote = |t: &str| {
        let plain = t.chars().all(|c| {
            matches!(c, ' ' | '-' | '/' | ':' | '(' | ')' | '$' | '€' | '£')
                || (c == '%' && e.name == "number:percentage-style")
        });
        if plain {
            t.to_owned()
        } else {
            format!("\"{}\"", t.replace('"', ""))
        }
    };
    let long = |e: &Element| e.attr("number:style") == Some("long");
    for p in e.elements() {
        match p.name.as_str() {
            "number:text" => out.push_str(&quote(&p.text_content())),
            "number:currency-symbol" => out.push_str(&quote(&p.text_content())),
            "number:number" | "number:scientific-number" => {
                let n = |name: &str| p.attr(name).and_then(|v| v.parse::<usize>().ok());
                let whole = n("number:min-integer-digits").unwrap_or(1).min(20);
                if p.attr("number:grouping") == Some("true") {
                    let digits = format!(
                        "{}{}",
                        "#".repeat(4usize.saturating_sub(whole)),
                        "0".repeat(whole)
                    );
                    let at = digits.len() - 3;
                    let _ = write!(out, "{},{}", &digits[..at], &digits[at..]);
                } else {
                    out.push_str(&if whole == 0 {
                        "#".into()
                    } else {
                        "0".repeat(whole)
                    });
                }
                match n("number:decimal-places") {
                    Some(d) if d > 0 => {
                        let _ = write!(out, ".{}", "0".repeat(d.min(20)));
                    }
                    None if p.name == "number:number"
                        && e.attr("style:name").is_some()
                        && whole == 1 =>
                    {
                        // "General" is a number style without decimal places.
                        if e.elements().count() == 1 && e.name == "number:number-style" {
                            return "General".into();
                        }
                    }
                    _ => {}
                }
                if p.name == "number:scientific-number" {
                    let _ = write!(
                        out,
                        "E+{}",
                        "0".repeat(n("number:min-exponent-digits").unwrap_or(2).min(4))
                    );
                }
            }
            "number:year" => out.push_str(if long(p) { "yyyy" } else { "yy" }),
            "number:month" => {
                out.push_str(match (p.attr("number:textual") == Some("true"), long(p)) {
                    (true, true) => "mmmm",
                    (true, false) => "mmm",
                    (false, true) => "mm",
                    (false, false) => "m",
                })
            }
            "number:day" => out.push_str(if long(p) { "dd" } else { "d" }),
            "number:day-of-week" => out.push_str(if long(p) { "dddd" } else { "ddd" }),
            "number:hours" => {
                let elapsed = e.attr("number:truncate-on-overflow") == Some("false");
                out.push_str(match (elapsed, long(p)) {
                    (true, _) => "[h]",
                    (_, true) => "hh",
                    _ => "h",
                });
            }
            "number:minutes" => out.push_str(if long(p) { "mm" } else { "m" }),
            "number:seconds" => out.push_str(if long(p) { "ss" } else { "s" }),
            "number:am-pm" => out.push_str("AM/PM"),
            "number:text-content" => out.push('@'),
            _ => {}
        }
    }
    if out.is_empty() {
        "General".into()
    } else {
        out
    }
}

fn color(value: Option<&str>) -> Option<Option<Color>> {
    match value? {
        "transparent" => Some(None),
        text => Color::parse(text).map(Some),
    }
}

fn border(text: &str) -> Option<Border> {
    let mut parts = text.split_whitespace();
    let width = points(parts.next()?)?;
    let style = match parts.next()? {
        "none" | "hidden" => return None,
        "dashed" => LineStyle::Dashed,
        "dotted" => LineStyle::Dotted,
        "double" => LineStyle::Double,
        _ if width < 1.0 => LineStyle::Thin,
        _ if width < 2.0 => LineStyle::Medium,
        _ => LineStyle::Thick,
    };
    Some(Border {
        style,
        color: parts.next().and_then(Color::parse).unwrap_or(Color(0)),
    })
}

fn apply_properties(style: &mut Style, e: &Element) {
    if let Some(t) = e.child("style:text-properties") {
        if let Some(name) = t
            .attr("style:font-name")
            .or_else(|| t.attr("fo:font-family"))
        {
            style.font = name.trim_matches('\'').into();
        }
        if let Some(size) = t.attr("fo:font-size").and_then(points) {
            style.size = size;
        }
        if let Some(weight) = t.attr("fo:font-weight") {
            style.bold = weight == "bold" || weight.parse::<u32>().is_ok_and(|w| w >= 600);
        }
        if let Some(v) = t.attr("fo:font-style") {
            style.italic = v != "normal";
        }
        if let Some(v) = t.attr("style:text-underline-style") {
            style.underline = v != "none";
        }
        if let Some(v) = t.attr("style:text-line-through-style") {
            style.strike = v != "none";
        }
        if let Some(c) = color(t.attr("fo:color")) {
            style.color = c;
        }
    }
    if let Some(p) = e.child("style:paragraph-properties") {
        style.align = match p.attr("fo:text-align") {
            Some("center") => Some(HAlign::Center),
            Some("end" | "right") => Some(HAlign::Right),
            Some("start" | "left") => Some(HAlign::Left),
            Some("justify") => Some(HAlign::Justify),
            _ => style.align,
        };
        if let Some(margin) = p.attr("fo:margin-left").and_then(points) {
            style.indent = (margin / 9.0).round().clamp(0.0, 15.0) as u32;
        }
    }
    if let Some(c) = e.child("style:table-cell-properties") {
        if let Some(fill) = color(c.attr("fo:background-color")) {
            style.fill = fill;
        }
        match c.attr("style:vertical-align") {
            Some("top") => style.valign = VAlign::Top,
            Some("middle") => style.valign = VAlign::Center,
            Some("bottom") => style.valign = VAlign::Bottom,
            _ => {}
        }
        if let Some(wrap) = c.attr("fo:wrap-option") {
            style.wrap = wrap == "wrap";
        }
        if let Some(all) = c.attr("fo:border") {
            style.borders = [border(all); 4];
        }
        for (side, name) in [
            "fo:border-top",
            "fo:border-right",
            "fo:border-bottom",
            "fo:border-left",
        ]
        .iter()
        .enumerate()
        {
            if let Some(text) = c.attr(name) {
                style.borders[side] = border(text);
            }
        }
        // "Automatic" alignment is the default whatever the paragraph says.
        if c.attr("style:text-align-source") == Some("value-type") {
            style.align = None;
        }
    }
}

fn read_styles(lists: &[&Element], out: &mut Sheets) {
    let all: Vec<&Element> = lists.iter().flat_map(|l| l.elements()).collect();
    let formats: HashMap<&str, String> = all
        .iter()
        .filter(|e| e.name.starts_with("number:"))
        .filter_map(|e| Some((e.attr("style:name")?, format_code(e))))
        .collect();
    let named: HashMap<&str, &Element> = all
        .iter()
        .filter(|e| e.name == "style:style" && e.attr("style:family") == Some("table-cell"))
        .filter_map(|e| Some((e.attr("style:name")?, *e)))
        .collect();
    let base = {
        let mut base = Style {
            base: None,
            ..Style::default()
        };
        for e in all.iter().filter(|e| {
            e.name == "style:default-style" && e.attr("style:family") == Some("table-cell")
        }) {
            apply_properties(&mut base, e);
        }
        base
    };
    for (name, element) in &named {
        // Parents first; the limit guards against circles.
        let mut chain = vec![*element];
        while let Some(parent) = chain
            .last()
            .and_then(|e| named.get(e.attr("style:parent-style-name")?))
        {
            if chain.len() > 20 {
                break;
            }
            chain.push(parent);
        }
        let mut style = base.clone();
        for e in chain.into_iter().rev() {
            apply_properties(&mut style, e);
            if let Some(code) = e.attr("style:data-style-name").and_then(|n| formats.get(n)) {
                style.format = code.as_str().into();
            }
        }
        out.cells.insert((*name).to_owned(), style);
    }
    out.cells.entry(String::new()).or_insert(base);
    for e in all.iter().filter(|e| e.name == "style:style") {
        let Some(name) = e.attr("style:name") else {
            continue;
        };
        let length =
            |child: &str, attr: &str| e.child(child).and_then(|c| c.attr(attr)).and_then(points);
        if let Some(w) = length("style:table-column-properties", "style:column-width") {
            out.widths.insert(name.to_owned(), w / POINTS_PER_CHAR);
        }
        if let Some(h) = length("style:table-row-properties", "style:row-height") {
            out.heights.insert(name.to_owned(), h);
        }
        if e.child("style:table-properties")
            .and_then(|p| p.attr("table:display"))
            == Some("false")
        {
            out.hidden_tables.push(name.to_owned());
        }
    }
}

fn repeated(e: &Element, name: &str, max: u32) -> u32 {
    e.attr(name)
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(1)
        .clamp(1, u64::from(max)) as u32
}

pub fn read(package: &Package) -> Result<Loaded> {
    let mut found = Sheets::default();
    if package.contains("styles.xml") {
        let root = package.read_xml("styles.xml")?;
        let lists: Vec<&Element> = ["office:styles", "office:automatic-styles"]
            .iter()
            .filter_map(|n| root.child(n))
            .collect();
        read_styles(&lists, &mut found);
    }
    let mut book = Workbook::blank();
    book.state.sheets.clear();
    book.next_id = 0;
    let mut indexes: HashMap<String, u32> = HashMap::new();
    let mut lost: BTreeMap<&str, usize> = BTreeMap::new();
    let mut names = Vec::new();
    let text = package.read_text("content.xml")?;
    let mut reader = XmlReader::new(&text);
    loop {
        match reader.next_token()? {
            Token::Open { element: e, empty } => match e.name.as_str() {
                "office:automatic-styles" => {
                    let e = reader.finish(e, empty)?;
                    let common = std::mem::take(&mut found.cells);
                    read_styles(&[&e], &mut found);
                    // Automatic styles build on the common ones.
                    for list in [&e] {
                        for s in list.elements().filter(|s| s.name == "style:style") {
                            let (Some(name), Some(parent)) =
                                (s.attr("style:name"), s.attr("style:parent-style-name"))
                            else {
                                continue;
                            };
                            if let Some(mut style) = common.get(parent).cloned() {
                                let format = found.cells.get(name).map(|c| c.format.clone());
                                apply_properties(&mut style, s);
                                if let Some(format) =
                                    format.filter(|_| s.attr("style:data-style-name").is_some())
                                {
                                    style.format = format;
                                }
                                found.cells.insert(name.to_owned(), style);
                            }
                        }
                    }
                    for (name, style) in common {
                        if name.is_empty() {
                            found.cells.insert(name, style);
                        } else {
                            found.cells.entry(name).or_insert(style);
                        }
                    }
                }
                "table:table" => {
                    let name = e.attr("table:name").unwrap_or("Sheet").to_owned();
                    let mut sheet = book.new_sheet(&name);
                    if e.attr("table:style-name")
                        .is_some_and(|n| found.hidden_tables.iter().any(|h| h == n))
                    {
                        sheet.visibility = Visibility::Hidden;
                    }
                    if !empty {
                        read_table(
                            &mut reader,
                            &mut sheet,
                            &found,
                            &mut book,
                            &mut indexes,
                            &mut lost,
                        )?;
                    }
                    book.state.sheets.push(Arc::new(sheet));
                }
                "table:named-range" => {
                    if let (Some(name), Some(at)) =
                        (e.attr("table:name"), e.attr("table:cell-range-address"))
                    {
                        names.push(crate::workbook::Name {
                            name: name.into(),
                            sheet: None,
                            formula: Arc::new(
                                Formula::parse(&reference_from(at))
                                    .unwrap_or_else(|_| Formula::keep(at, Vec::new())),
                            ),
                            hidden: false,
                            kept: Vec::new(),
                        });
                    }
                    reader.skip(empty)?;
                }
                "table:content-validations" => {
                    *lost.entry("input rules").or_default() += 1;
                    reader.skip(empty)?;
                }
                "office:scripts" | "office:font-face-decls" => reader.skip(empty)?,
                _ => {}
            },
            Token::End => break,
            _ => {}
        }
    }
    if !book.state.sheets.iter().any(|s| s.is_visible()) {
        return Err(Error::malformed("the spreadsheet has no visible sheet"));
    }
    book.state.names = Arc::new(names);
    book.state.active = book
        .state
        .sheets
        .iter()
        .position(|s| s.is_visible())
        .unwrap_or(0);
    let missing = book.formulas_without_result();
    book.recalculate(&Dirty::Cells(missing));
    let mut warnings = Vec::new();
    if !lost.is_empty() {
        let list: Vec<String> = lost.iter().map(|(what, n)| format!("{n} {what}")).collect();
        warnings.push(format!(
            "This file contains things NexOffice cannot use in OpenDocument files: {}. They will be missing if you save over the original.",
            list.join(", ")
        ));
    }
    Ok(Loaded { book, warnings })
}

fn read_table(
    reader: &mut XmlReader,
    sheet: &mut Sheet,
    found: &Sheets,
    book: &mut Workbook,
    indexes: &mut HashMap<String, u32>,
    lost: &mut BTreeMap<&str, usize>,
) -> Result<()> {
    let mut style_of = |name: &str| -> u32 {
        if let Some(i) = indexes.get(name) {
            return *i;
        }
        let index = found.cells.get(name).map_or(0, |s| book.intern(s.clone()));
        indexes.insert(name.to_owned(), index);
        index
    };
    let (mut row, mut next_col) = (0u32, 0u32);
    let mut row_repeat = 1;
    let mut line = crate::sheet::Row::default();
    let mut col = 0u32;
    let mut merges = Vec::new();
    let mut total = 0;
    loop {
        match reader.next_token()? {
            Token::Open { element: e, empty } => match e.name.as_str() {
                "table:table-column" => {
                    let count = repeated(&e, "table:number-columns-repeated", MAX_COLS);
                    let last = next_col.saturating_add(count).min(MAX_COLS);
                    let width = e
                        .attr("table:style-name")
                        .and_then(|n| found.widths.get(n))
                        .copied();
                    let hidden = e.attr("table:visibility").is_some_and(|v| v != "visible");
                    let style = e
                        .attr("table:default-cell-style-name")
                        .map_or(0, &mut style_of);
                    if next_col < last && (width.is_some() || hidden || style > 0) {
                        sheet.change_cols(next_col, last - 1, |c| {
                            c.width = width;
                            c.hidden = hidden;
                            c.style = (style > 0).then_some(style);
                        });
                    }
                    next_col = last;
                    reader.skip(empty)?;
                }
                "table:table-row" => {
                    row_repeat = repeated(&e, "table:number-rows-repeated", MAX_ROWS);
                    let info = RowInfo {
                        height: e
                            .attr("table:style-name")
                            .and_then(|n| found.heights.get(n))
                            .copied(),
                        hidden: e.attr("table:visibility").is_some_and(|v| v != "visible"),
                        custom: true,
                        ..RowInfo::default()
                    };
                    // Long runs at the end of a sheet only describe unused rows.
                    if (info.height.is_some() || info.hidden) && row_repeat < 10_000 {
                        for r in row..row.saturating_add(row_repeat).min(MAX_ROWS) {
                            sheet.row_info.insert(r, info);
                        }
                    }
                    col = 0;
                    if empty {
                        row = row.saturating_add(row_repeat);
                    }
                }
                "table:table-cell" | "table:covered-table-cell" => {
                    let count = repeated(&e, "table:number-columns-repeated", MAX_COLS);
                    let e = reader.finish(e, empty)?;
                    let covered = e.name == "table:covered-table-cell";
                    let mut cell = read_cell(&e);
                    cell.style = match e.attr("table:style-name") {
                        Some(name) => style_of(name),
                        None => sheet.default_style(row, col),
                    };
                    if e.child("office:annotation").is_some() {
                        *lost.entry("comments").or_default() += 1;
                    }
                    let objects = e.elements().filter(|c| c.name.starts_with("draw:")).count();
                    if objects > 0 {
                        *lost.entry("charts, pictures or shapes").or_default() += objects;
                    }
                    let span = |n: &str| {
                        e.attr(n)
                            .and_then(|v| v.parse::<u32>().ok())
                            .unwrap_or(1)
                            .max(1)
                    };
                    let (down, across) = (
                        span("table:number-rows-spanned"),
                        span("table:number-columns-spanned"),
                    );
                    if (down > 1 || across > 1) && row < MAX_ROWS && col < MAX_COLS {
                        merges.push(Area {
                            r1: row,
                            c1: col,
                            r2: row.saturating_add(down - 1).min(MAX_ROWS - 1),
                            c2: col.saturating_add(across - 1).min(MAX_COLS - 1),
                        });
                    }
                    // A long run of formatted but empty cells fills the rest of the sheet.
                    let worth = !cell.is_default()
                        && !(cell.value.is_empty() && cell.formula.is_none() && count > 1000);
                    if worth && !covered {
                        for c in col..col.saturating_add(count).min(MAX_COLS) {
                            line.0.push((c, cell.clone()));
                        }
                    }
                    col = col.saturating_add(count);
                }
                "table:shapes" => {
                    *lost.entry("charts, pictures or shapes").or_default() +=
                        reader.finish(e, empty)?.elements().count();
                }
                "table:table-row-group"
                | "table:table-header-rows"
                | "table:table-rows"
                | "table:table-column-group"
                | "table:table-header-columns"
                | "table:table-columns" => {}
                "table:named-expressions" => reader.skip(empty)?,
                _ => reader.skip(empty)?,
            },
            Token::Close(name) if name == "table:table-row" => {
                let blank = line
                    .0
                    .iter()
                    .all(|c| c.1.value.is_empty() && c.1.formula.is_none());
                if !line.0.is_empty() && !(blank && row_repeat > 1000) {
                    let done = Arc::new(std::mem::take(&mut line));
                    total += done.0.len() * row_repeat as usize;
                    if total > MAX_CELLS {
                        return Err(Error::TooLarge(
                            "a sheet has more than 10 million cells".into(),
                        ));
                    }
                    sheet.width_used = sheet.width_used.max(done.0.last().map_or(0, |c| c.0 + 1));
                    for r in row..row.saturating_add(row_repeat).min(MAX_ROWS) {
                        sheet.rows.insert(r, done.clone());
                    }
                }
                line.0.clear();
                row = row.saturating_add(row_repeat);
            }
            Token::Close(name) if name == "table:table" => {
                sheet.merges = Arc::new(merges);
                return Ok(());
            }
            Token::End => return Err(Error::malformed("the sheet ends unexpectedly")),
            _ => {}
        }
    }
}

fn paragraphs(e: &Element) -> String {
    fn walk(e: &Element, out: &mut String) {
        for node in &e.children {
            match node {
                nex_core::xml::Node::Text(t) => out.push_str(t),
                nex_core::xml::Node::Element(c) => match c.name.as_str() {
                    "text:s" => {
                        let n = c
                            .attr("text:c")
                            .and_then(|v| v.parse::<usize>().ok())
                            .unwrap_or(1)
                            .min(10_000);
                        out.extend(std::iter::repeat_n(' ', n));
                    }
                    "text:tab" => out.push('\t'),
                    "text:line-break" => out.push('\n'),
                    _ => walk(c, out),
                },
            }
        }
    }
    let mut out = String::new();
    for (i, p) in e.elements().filter(|c| c.name == "text:p").enumerate() {
        if i > 0 {
            out.push('\n');
        }
        walk(p, &mut out);
    }
    out
}

fn read_cell(e: &Element) -> Cell {
    let mut cell = Cell::default();
    let text = paragraphs(e);
    let n = e
        .attr("office:value")
        .and_then(|v| v.parse::<f64>().ok())
        .filter(|n| n.is_finite());
    cell.value = match e
        .attr("office:value-type")
        .or_else(|| e.attr("calcext:value-type"))
    {
        Some("float" | "percentage" | "currency") => n.map_or(Value::Empty, Value::Number),
        Some("boolean") => Value::Bool(e.attr("office:boolean-value") == Some("true")),
        Some("date") => {
            let date = e.attr("office:date-value").unwrap_or_default();
            match crate::input::parse(date.split('.').next().unwrap_or(date)) {
                (number @ Value::Number(_), _) => number,
                _ => Value::text(text),
            }
        }
        Some("time") => duration(e.attr("office:time-value").unwrap_or_default())
            .map_or(Value::text(text), Value::Number),
        Some("string") => match e.attr("office:string-value") {
            Some(value) => Value::text(value),
            None => Value::text(text),
        },
        _ if text.is_empty() => Value::Empty,
        _ => Value::text(text),
    };
    if let Some(f) = e.attr("table:formula") {
        if let Value::Text(t) = &cell.value
            && let Some(error) = ErrorKind::parse(t)
        {
            cell.value = Value::Error(error);
        }
        let text = formula_from(f);
        let parsed = Formula::parse(&text).unwrap_or_else(|_| Formula::keep(&text, Vec::new()));
        cell.formula = Some(Arc::new(parsed));
    }
    cell
}

/// `PT12H30M00S` as a part of a day.
fn duration(text: &str) -> Option<f64> {
    let (negative, text) = text.strip_prefix('-').map_or((false, text), |t| (true, t));
    let mut total = 0.0;
    let mut number = String::new();
    for c in text.strip_prefix("PT")?.chars() {
        if c.is_ascii_digit() || c == '.' {
            number.push(c);
            continue;
        }
        let n: f64 = std::mem::take(&mut number).parse().ok()?;
        total += n * match c {
            'H' => 3600.0,
            'M' => 60.0,
            'S' => 1.0,
            _ => return None,
        };
    }
    let days = total / 86_400.0;
    Some(if negative { -days } else { days })
}

// ---------------------------------------------------------------- writing

const NAMESPACES: &str = "xmlns:office=\"urn:oasis:names:tc:opendocument:xmlns:office:1.0\" xmlns:style=\"urn:oasis:names:tc:opendocument:xmlns:style:1.0\" xmlns:text=\"urn:oasis:names:tc:opendocument:xmlns:text:1.0\" xmlns:table=\"urn:oasis:names:tc:opendocument:xmlns:table:1.0\" xmlns:fo=\"urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0\" xmlns:number=\"urn:oasis:names:tc:opendocument:xmlns:datastyle:1.0\" xmlns:of=\"urn:oasis:names:tc:opendocument:xmlns:of:1.2\" office:version=\"1.3\"";

pub fn write(book: &Workbook) -> Result<(Vec<u8>, Vec<String>)> {
    let mut auto = String::new();
    let mut body = String::new();
    let mut formats: HashMap<Arc<str>, String> = HashMap::new();
    let mut used = vec![false; book.styles.len()];
    for sheet in &book.state.sheets {
        sheet
            .rows
            .values()
            .flat_map(|l| &l.0)
            .for_each(|c| used[c.1.style as usize] = true);
        sheet
            .cols
            .iter()
            .filter_map(|c| c.style)
            .for_each(|s| used[s as usize] = true);
    }
    for (i, style) in book.styles.iter().enumerate().filter(|(i, _)| used[*i]) {
        let format = if &*style.format == "General" {
            None
        } else {
            let next = formats.len();
            Some(
                formats
                    .entry(style.format.clone())
                    .or_insert_with(|| {
                        let name = format!("N{next}");
                        write_format(&mut auto, &name, &style.format);
                        name
                    })
                    .clone(),
            )
        };
        write_style(&mut auto, i, style, format.as_deref());
    }
    let (mut widths, mut heights) = (Lengths::new("co"), Lengths::new("ro"));
    let mut objects = 0;
    let mut frozen = false;
    for sheet in book.state.sheets.iter().filter(|s| !s.foreign) {
        objects += sheet.objects.len();
        frozen |= sheet.freeze != (0, 0);
        write_table(&mut body, book, sheet, &mut widths, &mut heights);
    }
    for (name, w) in widths.list() {
        let _ = write!(
            auto,
            "<style:style style:name=\"{name}\" style:family=\"table-column\"><style:table-column-properties style:column-width=\"{w}pt\"/></style:style>"
        );
    }
    for (name, h) in heights.list() {
        let _ = write!(
            auto,
            "<style:style style:name=\"{name}\" style:family=\"table-row\"><style:table-row-properties style:row-height=\"{h}pt\" style:use-optimal-row-height=\"false\"/></style:style>"
        );
    }
    auto.push_str("<style:style style:name=\"ta1\" style:family=\"table\"><style:table-properties table:display=\"true\"/></style:style><style:style style:name=\"ta2\" style:family=\"table\"><style:table-properties table:display=\"false\"/></style:style>");
    let mut names = String::new();
    for name in book
        .state
        .names
        .iter()
        .filter(|n| !n.name.starts_with("_xlnm"))
    {
        if let Some((r, _)) =
            refs::read(&name.formula.text).filter(|(_, length)| *length == name.formula.text.len())
        {
            let text = formula_to(&name.formula.text);
            let address = text.trim_start_matches("of:=").trim_matches(['[', ']']);
            let base = r
                .sheet
                .as_ref()
                .map(|s| format!("${}.$A$1", refs::quote_sheet(s)))
                .unwrap_or_default();
            let _ = write!(
                names,
                "<table:named-range table:name=\"{}\" table:base-cell-address=\"{}\" table:cell-range-address=\"{}\"/>",
                escape(&name.name),
                escape(&base),
                escape(address)
            );
        }
    }
    if !names.is_empty() {
        let _ = write!(
            body,
            "<table:named-expressions>{names}</table:named-expressions>"
        );
    }
    let content = format!(
        "{DECLARATION}<office:document-content {NAMESPACES}><office:automatic-styles>{auto}</office:automatic-styles><office:body><office:spreadsheet>{body}</office:spreadsheet></office:body></office:document-content>"
    );
    let default = &book.styles[0];
    let mut base = String::new();
    text_properties(&mut base, default);
    let styles = format!(
        "{DECLARATION}<office:document-styles {NAMESPACES}><office:styles><style:default-style style:family=\"table-cell\">{base}</style:default-style><style:style style:name=\"Default\" style:family=\"table-cell\"/></office:styles></office:document-styles>"
    );
    let manifest = format!(
        "{DECLARATION}<manifest:manifest xmlns:manifest=\"urn:oasis:names:tc:opendocument:xmlns:manifest:1.0\" manifest:version=\"1.3\"><manifest:file-entry manifest:full-path=\"/\" manifest:version=\"1.3\" manifest:media-type=\"{MIME}\"/><manifest:file-entry manifest:full-path=\"content.xml\" manifest:media-type=\"text/xml\"/><manifest:file-entry manifest:full-path=\"styles.xml\" manifest:media-type=\"text/xml\"/></manifest:manifest>"
    );
    let bytes = Package::build(&[
        ("mimetype", MIME.as_bytes()),
        ("content.xml", content.as_bytes()),
        ("styles.xml", styles.as_bytes()),
        ("META-INF/manifest.xml", manifest.as_bytes()),
    ])?;
    let mut warnings = Vec::new();
    if objects > 0 {
        warnings.push(format!(
            "{objects} chart(s) or picture(s) were not saved. Use XLSX to keep them."
        ));
    }
    if frozen {
        warnings.push("Frozen panes were not saved in the OpenDocument file.".into());
    }
    if book
        .state
        .sheets
        .iter()
        .any(|s| s.filter.is_some() || !s.extras.is_empty())
    {
        warnings.push("Filters, conditional formatting, input rules and page settings are not saved in OpenDocument files.".into());
    }
    Ok((bytes, warnings))
}

/// Named styles for the different widths or heights.
struct Lengths {
    prefix: &'static str,
    items: BTreeMap<u64, f64>,
}

impl Lengths {
    fn new(prefix: &'static str) -> Self {
        Self {
            prefix,
            items: BTreeMap::new(),
        }
    }

    fn name(&mut self, points: f64) -> String {
        let key = (points * 1000.0).round() as u64;
        self.items.insert(key, points);
        format!("{}{key}", self.prefix)
    }

    fn list(&self) -> impl Iterator<Item = (String, f64)> {
        self.items
            .iter()
            .map(|(k, v)| (format!("{}{k}", self.prefix), (v * 1000.0).round() / 1000.0))
    }
}

fn text_properties(out: &mut String, s: &Style) {
    let _ = write!(
        out,
        "<style:text-properties fo:font-family=\"{}\" fo:font-size=\"{}pt\" fo:font-weight=\"{}\" fo:font-style=\"{}\"",
        escape(&s.font),
        s.size,
        if s.bold { "bold" } else { "normal" },
        if s.italic { "italic" } else { "normal" }
    );
    if s.underline {
        out.push_str(" style:text-underline-style=\"solid\" style:text-underline-width=\"auto\" style:text-underline-color=\"font-color\"");
    }
    if s.strike {
        out.push_str(" style:text-line-through-style=\"solid\"");
    }
    if let Some(c) = s.color {
        let _ = write!(out, " fo:color=\"#{}\"", c.hex());
    }
    out.push_str("/>");
}

fn write_style(out: &mut String, index: usize, s: &Style, format: Option<&str>) {
    let _ = write!(
        out,
        "<style:style style:name=\"ce{index}\" style:family=\"table-cell\" style:parent-style-name=\"Default\""
    );
    if let Some(format) = format {
        let _ = write!(out, " style:data-style-name=\"{format}\"");
    }
    let _ = write!(
        out,
        "><style:table-cell-properties style:vertical-align=\"{}\" fo:wrap-option=\"{}\" style:text-align-source=\"{}\"",
        match s.valign {
            VAlign::Top => "top",
            VAlign::Center => "middle",
            VAlign::Bottom => "bottom",
        },
        if s.wrap { "wrap" } else { "no-wrap" },
        if s.align.is_some() {
            "fix"
        } else {
            "value-type"
        }
    );
    if let Some(c) = s.fill {
        let _ = write!(out, " fo:background-color=\"#{}\"", c.hex());
    }
    for (side, border) in ["top", "right", "bottom", "left"].iter().zip(&s.borders) {
        if let Some(b) = border {
            let (width, line) = match b.style {
                LineStyle::Thin | LineStyle::Hair => (0.75, "solid"),
                LineStyle::Medium => (1.5, "solid"),
                LineStyle::Thick => (2.5, "solid"),
                LineStyle::Dashed => (0.75, "dashed"),
                LineStyle::Dotted => (0.75, "dotted"),
                LineStyle::Double => (2.5, "double"),
            };
            let _ = write!(
                out,
                " fo:border-{side}=\"{width}pt {line} #{}\"",
                b.color.hex()
            );
        }
    }
    out.push_str("/>");
    if s.align.is_some() || s.indent > 0 {
        let align = match s.align {
            Some(HAlign::Center) => "center",
            Some(HAlign::Right) => "end",
            Some(HAlign::Justify) => "justify",
            _ => "start",
        };
        let _ = write!(
            out,
            "<style:paragraph-properties fo:text-align=\"{align}\" fo:margin-left=\"{}pt\"/>",
            s.indent * 9
        );
    }
    text_properties(out, s);
    out.push_str("</style:style>");
}

/// Writes the first section of a number format. Others have no simple counterpart.
fn write_format(out: &mut String, name: &str, code: &str) {
    let section = numfmt::first_section(code);
    let parts = &section.parts;
    let has = |p: &Part| parts.contains(p);
    let element = if section.is_date {
        let has_day = parts
            .iter()
            .any(|p| matches!(p, Part::Date('y' | 'm' | 'd', _)));
        if has_day { "date-style" } else { "time-style" }
    } else if has(&Part::Text) {
        "text-style"
    } else if has(&Part::Percent) {
        "percentage-style"
    } else {
        "number-style"
    };
    let _ = write!(out, "<number:{element} style:name=\"{name}\"");
    if parts.iter().any(|p| matches!(p, Part::Elapsed(..))) {
        out.push_str(" number:truncate-on-overflow=\"false\"");
    }
    out.push('>');
    let decimals = parts
        .iter()
        .skip_while(|p| **p != Part::Point)
        .filter(|p| matches!(p, Part::Digit(_)))
        .count();
    let whole = parts
        .iter()
        .take_while(|p| **p != Part::Point)
        .filter(|p| **p == Part::Digit('0'))
        .count();
    let mut number_done = false;
    for part in parts {
        let long = |n: usize| if n >= 2 { " number:style=\"long\"" } else { "" };
        match part {
            Part::Literal(t) => {
                let _ = write!(out, "<number:text>{}</number:text>", escape(t));
            }
            Part::Percent => out.push_str("<number:text>%</number:text>"),
            Part::Text => out.push_str("<number:text-content/>"),
            Part::Digit(_) | Part::General if !number_done => {
                number_done = true;
                let exponent = parts.iter().any(|p| matches!(p, Part::Exponent(_)));
                let _ = write!(
                    out,
                    "<number:{} number:decimal-places=\"{decimals}\" number:min-integer-digits=\"{whole}\"{}{}/>",
                    if exponent {
                        "scientific-number"
                    } else {
                        "number"
                    },
                    if section.grouping {
                        " number:grouping=\"true\""
                    } else {
                        ""
                    },
                    if exponent {
                        " number:min-exponent-digits=\"2\""
                    } else {
                        ""
                    }
                );
            }
            Part::Date('y', n) => {
                let _ = write!(
                    out,
                    "<number:year{}/>",
                    if *n > 2 { " number:style=\"long\"" } else { "" }
                );
            }
            Part::Date('m', n) => {
                let text = if *n > 2 {
                    " number:textual=\"true\""
                } else {
                    ""
                };
                let style = if *n == 2 || *n == 4 {
                    " number:style=\"long\""
                } else {
                    ""
                };
                let _ = write!(out, "<number:month{style}{text}/>");
            }
            Part::Date('d', n) if *n > 2 => {
                let _ = write!(
                    out,
                    "<number:day-of-week{}/>",
                    if *n > 3 { " number:style=\"long\"" } else { "" }
                );
            }
            Part::Date('d', n) => {
                let _ = write!(out, "<number:day{}/>", long(*n));
            }
            Part::Date('h', n) | Part::Elapsed('h', n) => {
                let _ = write!(out, "<number:hours{}/>", long(*n));
            }
            Part::Date('n', n) | Part::Elapsed('m', n) => {
                let _ = write!(out, "<number:minutes{}/>", long(*n));
            }
            Part::Date(_, n) | Part::Elapsed(_, n) => {
                let _ = write!(out, "<number:seconds{}/>", long(*n));
            }
            Part::HalfDay(_) => out.push_str("<number:am-pm/>"),
            _ => {}
        }
    }
    let _ = write!(out, "</number:{element}>");
}

fn write_table(
    out: &mut String,
    book: &Workbook,
    sheet: &Sheet,
    widths: &mut Lengths,
    heights: &mut Lengths,
) {
    let _ = write!(
        out,
        "<table:table table:name=\"{}\" table:style-name=\"{}\">",
        escape(&sheet.name),
        if sheet.visibility == Visibility::Visible {
            "ta1"
        } else {
            "ta2"
        }
    );
    // Columns
    let mut next = 0;
    let column = |out: &mut String, count: u32, width: String, hidden: bool, style: Option<u32>| {
        let _ = write!(out, "<table:table-column table:style-name=\"{width}\"");
        if count > 1 {
            let _ = write!(out, " table:number-columns-repeated=\"{count}\"");
        }
        if hidden {
            out.push_str(" table:visibility=\"collapse\"");
        }
        if let Some(s) = style {
            let _ = write!(out, " table:default-cell-style-name=\"ce{s}\"");
        }
        out.push_str("/>");
    };
    let default = widths.name(sheet.default_width * POINTS_PER_CHAR);
    for c in &sheet.cols {
        if c.first > next {
            column(out, c.first - next, default.clone(), false, None);
        }
        let width = widths.name(c.width.unwrap_or(sheet.default_width) * POINTS_PER_CHAR);
        column(out, c.last - c.first + 1, width, c.hidden, c.style);
        next = c.last + 1;
    }
    if next < sheet.width_used.max(1) {
        column(out, sheet.width_used.max(1) - next, default, false, None);
    }
    // Cells inside a merged range, other than its first one.
    let covered = |r: u32, c: u32| {
        sheet
            .merges
            .iter()
            .any(|m| m.contains(r, c) && (m.r1, m.c1) != (r, c))
    };
    let last_merge = sheet.merges.iter().map(|m| m.r2 + 1).max().unwrap_or(0);
    let mut rows: Vec<u32> = sheet
        .rows
        .keys()
        .chain(sheet.row_info.keys())
        .chain(sheet.filtered.iter())
        .copied()
        .collect();
    rows.extend(
        sheet
            .merges
            .iter()
            .flat_map(|m| m.r1..=m.r2.min(m.r1 + 10_000)),
    );
    rows.sort_unstable();
    rows.dedup();
    let mut next_row = 0;
    if rows.is_empty() {
        out.push_str("<table:table-row><table:table-cell/></table:table-row>");
    }
    for row in rows {
        if row > next_row {
            let _ = write!(
                out,
                "<table:table-row table:number-rows-repeated=\"{}\"><table:table-cell/></table:table-row>",
                row - next_row
            );
        }
        next_row = row + 1;
        let info = sheet.row_info.get(&row).copied().unwrap_or_default();
        out.push_str("<table:table-row");
        if let Some(h) = info.height {
            let _ = write!(out, " table:style-name=\"{}\"", heights.name(h));
        }
        if info.hidden {
            out.push_str(" table:visibility=\"collapse\"");
        } else if sheet.filtered.contains(&row) {
            out.push_str(" table:visibility=\"filter\"");
        }
        out.push('>');
        let empty = crate::sheet::Row::default();
        let line = sheet.rows.get(&row).map_or(&empty, |l| &**l);
        let mut places: Vec<u32> = line.0.iter().map(|c| c.0).collect();
        if row < last_merge {
            places.extend(
                sheet
                    .merges
                    .iter()
                    .filter(|m| m.r1 <= row && row <= m.r2)
                    .flat_map(|m| m.c1..=m.c2.min(m.c1 + 1000)),
            );
            places.sort_unstable();
            places.dedup();
        }
        let mut next_col = 0;
        for col in places {
            if col > next_col {
                let _ = write!(
                    out,
                    "<table:table-cell table:number-columns-repeated=\"{}\"/>",
                    col - next_col
                );
            }
            next_col = col + 1;
            if row < last_merge && covered(row, col) {
                out.push_str("<table:covered-table-cell/>");
                continue;
            }
            let merge = if row < last_merge {
                sheet.merge_at(row, col)
            } else {
                None
            };
            write_cell(out, book, line.get(col), merge);
        }
        if next_col == 0 {
            out.push_str("<table:table-cell/>");
        }
        out.push_str("</table:table-row>");
    }
    out.push_str("</table:table>");
}

fn write_cell(out: &mut String, book: &Workbook, cell: Option<&Cell>, merge: Option<Area>) {
    out.push_str("<table:table-cell");
    if let Some(m) = merge {
        let _ = write!(
            out,
            " table:number-columns-spanned=\"{}\" table:number-rows-spanned=\"{}\"",
            m.cols(),
            m.rows()
        );
    }
    let Some(cell) = cell else {
        out.push_str("/>");
        return;
    };
    let _ = write!(out, " table:style-name=\"ce{}\"", cell.style);
    if let Some(f) = &cell.formula {
        let _ = write!(
            out,
            " table:formula=\"{}\"",
            escape(&formula_to(&crate::xlsx::strip_prefixes(&f.text)))
        );
    }
    let format = &book.style(cell.style).format;
    let shown = numfmt::format(&cell.value, format, book.date1904).text;
    match &cell.value {
        Value::Empty => {
            out.push_str("/>");
            return;
        }
        Value::Number(n) => {
            let shift = if book.date1904 {
                crate::date::SHIFT_1904
            } else {
                0.0
            };
            let serial = n + shift;
            if numfmt::is_date(format) && (1.0..2_958_466.0).contains(&serial) {
                let code = if serial.fract() == 0.0 {
                    "yyyy-mm-dd"
                } else {
                    "yyyy-mm-dd\"T\"hh:mm:ss"
                };
                let date = numfmt::format(&Value::Number(serial), code, false).text;
                let _ = write!(
                    out,
                    " office:value-type=\"date\" office:date-value=\"{date}\""
                );
            } else if numfmt::is_date(format) && *n >= 0.0 {
                let s = (n * 86_400.0).round() as u64;
                let _ = write!(
                    out,
                    " office:value-type=\"time\" office:time-value=\"PT{:02}H{:02}M{:02}S\"",
                    s / 3600,
                    s / 60 % 60,
                    s % 60
                );
            } else {
                let kind = if format.contains('%') {
                    "percentage"
                } else {
                    "float"
                };
                let _ = write!(out, " office:value-type=\"{kind}\" office:value=\"{n}\"");
            }
        }
        Value::Bool(b) => {
            let _ = write!(
                out,
                " office:value-type=\"boolean\" office:boolean-value=\"{b}\""
            );
        }
        Value::Text(_) | Value::Error(_) => out.push_str(" office:value-type=\"string\""),
    }
    out.push('>');
    let text = match &cell.value {
        Value::Text(t) => t.to_string(),
        _ => shown,
    };
    for line in text.split('\n') {
        out.push_str("<text:p>");
        let mut spaces = 0;
        let mut first = true;
        for c in line.chars() {
            if c == ' ' {
                spaces += 1;
                continue;
            }
            put_spaces(out, spaces, first);
            (spaces, first) = (0, false);
            if c == '\t' {
                out.push_str("<text:tab/>");
            } else {
                escape_into(c.encode_utf8(&mut [0; 4]), out);
            }
        }
        // Spaces at the end would be dropped by readers.
        if spaces > 0 {
            let _ = write!(out, "<text:s text:c=\"{spaces}\"/>");
        }
        out.push_str("</text:p>");
    }
    out.push_str("</table:table-cell>");
}

fn put_spaces(out: &mut String, count: usize, at_start: bool) {
    match (count, at_start) {
        (0, _) => {}
        (1, false) => out.push(' '),
        (n, true) => {
            let _ = write!(out, "<text:s text:c=\"{n}\"/>");
        }
        (n, false) => {
            let _ = write!(out, " <text:s text:c=\"{}\"/>", n - 1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formulas_translate_both_ways() {
        for (ods, own) in [
            ("of:=SUM([.A1:.B2];[$Other.C3])", "SUM(A1:B2,Other!C3)"),
            ("of:=IF([.$A$1]>1;\"a;b,c\";2)", "IF($A$1>1,\"a;b,c\",2)"),
            ("of:=['It''s a.b'.A1]*2", "'It''s a.b'!A1*2"),
            ("of:=SUM({1;2|3;4})", "SUM({1,2;3,4})"),
        ] {
            assert_eq!(formula_from(ods), own);
        }
        let own = "IF('My sheet'!$A1>1,SUM(B2:C$3),\"x,y\")";
        assert_eq!(
            formula_to(own),
            "of:=IF([$'My sheet'.$A1]>1;SUM([.B2:.C$3]);\"x,y\")"
        );
        assert_eq!(formula_from(&formula_to(own)), own);
    }
}
