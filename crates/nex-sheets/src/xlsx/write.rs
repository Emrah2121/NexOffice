use std::collections::HashMap;
use std::fmt::Write as _;
use std::sync::Arc;

use nex_core::opc::{Changes, Relationships, rels_name, resolve};
use nex_core::xml::{DECLARATION, Element, Node, escape_into};
use nex_core::{MediaStore, Package, Result};

use super::drawing::{self, Output};
use super::{add_prefixes, encode_text, styles};
use crate::address::{MAX_COLS, MAX_ROWS, cell_name, column_name};
use crate::chart::Body;
use crate::formula::refs;
use crate::sheet::{Rich, Sheet, Visibility};
use crate::value::Value;
use crate::workbook::Workbook;

const S: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const TYPE: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml";

/// Order of the elements in a worksheet. Programs reject files that do not follow it.
const ORDER: [&str; 38] = [
    "sheetPr",
    "dimension",
    "sheetViews",
    "sheetFormatPr",
    "cols",
    "sheetData",
    "sheetCalcPr",
    "sheetProtection",
    "protectedRanges",
    "scenarios",
    "autoFilter",
    "sortState",
    "dataConsolidate",
    "customSheetViews",
    "mergeCells",
    "phoneticPr",
    "conditionalFormatting",
    "dataValidations",
    "hyperlinks",
    "printOptions",
    "pageMargins",
    "pageSetup",
    "headerFooter",
    "rowBreaks",
    "colBreaks",
    "customProperties",
    "cellWatches",
    "ignoredErrors",
    "smartTags",
    "drawing",
    "legacyDrawing",
    "legacyDrawingHF",
    "picture",
    "oleObjects",
    "controls",
    "webPublishItems",
    "tableParts",
    "extLst",
];

/// The package behind a new workbook.
fn template() -> Result<Package> {
    let types = format!(
        "{DECLARATION}<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\
         <Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\
         <Default Extension=\"xml\" ContentType=\"application/xml\"/>\
         <Override PartName=\"/xl/workbook.xml\" ContentType=\"{TYPE}.sheet.main+xml\"/>\
         <Override PartName=\"/xl/styles.xml\" ContentType=\"{TYPE}.styles+xml\"/></Types>"
    );
    let rels = |inner: &str| {
        format!(
            "{DECLARATION}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">{inner}</Relationships>"
        )
    };
    let styles = format!(
        "{DECLARATION}<styleSheet xmlns=\"{S}\"><fonts count=\"1\"><font><sz val=\"11\"/><name val=\"Calibri\"/><family val=\"2\"/></font></fonts>\
         <fills count=\"2\"><fill><patternFill patternType=\"none\"/></fill><fill><patternFill patternType=\"gray125\"/></fill></fills>\
         <borders count=\"1\"><border><left/><right/><top/><bottom/><diagonal/></border></borders>\
         <cellStyleXfs count=\"1\"><xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\"/></cellStyleXfs>\
         <cellXfs count=\"1\"><xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\" xfId=\"0\"/></cellXfs>\
         <cellStyles count=\"1\"><cellStyle name=\"Normal\" xfId=\"0\" builtinId=\"0\"/></cellStyles></styleSheet>"
    );
    let workbook = format!(
        "{DECLARATION}<workbook xmlns=\"{S}\" xmlns:r=\"{R}\"><bookViews><workbookView/></bookViews><sheets/></workbook>"
    );
    Package::from_parts(&[
        ("[Content_Types].xml", types.as_bytes()),
        (
            "_rels/.rels",
            rels(&format!(
                "<Relationship Id=\"rId1\" Type=\"{R}/officeDocument\" Target=\"xl/workbook.xml\"/>"
            ))
            .as_bytes(),
        ),
        ("xl/workbook.xml", workbook.as_bytes()),
        (
            "xl/_rels/workbook.xml.rels",
            rels(&format!(
                "<Relationship Id=\"rId1\" Type=\"{R}/styles\" Target=\"styles.xml\"/>"
            ))
            .as_bytes(),
        ),
        ("xl/styles.xml", styles.as_bytes()),
    ])
}

/// Shared strings: those of the file, then new ones.
#[derive(Default)]
struct Strings {
    items: Vec<String>,
    plain: HashMap<Arc<str>, usize>,
    rich: HashMap<String, usize>,
    used: Vec<bool>,
    count: usize,
}

impl Strings {
    fn read(package: &Package, part: Option<&str>) -> Result<Self> {
        let mut out = Self::default();
        let Some(part) = part else { return Ok(out) };
        for si in package
            .read_xml(part)?
            .elements()
            .filter(|e| e.name == "si")
        {
            let index = out.items.len();
            let xml = si.to_xml();
            if si.elements().all(|e| e.name == "t") {
                let text: Arc<str> = super::decode_text(&si.text_content()).into();
                out.plain.entry(text).or_insert(index);
            } else {
                out.rich.entry(xml.clone()).or_insert(index);
            }
            out.items.push(xml);
        }
        out.used = vec![false; out.items.len()];
        Ok(out)
    }

    fn index(&mut self, text: &Arc<str>, rich: Option<&str>) -> usize {
        self.count += 1;
        let known = match rich {
            Some(xml) => self.rich.get(xml),
            None => self.plain.get(text),
        };
        if let Some(&index) = known {
            self.used[index] = true;
            return index;
        }
        let index = self.items.len();
        match rich {
            Some(xml) => {
                self.items.push(xml.to_owned());
                self.rich.insert(xml.to_owned(), index);
            }
            None => {
                let mut xml = String::from("<si>");
                write_text(&mut xml, text);
                xml.push_str("</si>");
                self.items.push(xml);
                self.plain.insert(text.clone(), index);
            }
        }
        self.used.push(true);
        index
    }

    /// Text that no cell uses any more is emptied: what a user deletes must not stay in the
    /// file. The entries remain, since untouched sheets refer to strings by position.
    fn to_xml(&self) -> String {
        let mut out = format!(
            "{DECLARATION}<sst xmlns=\"{S}\" count=\"{}\" uniqueCount=\"{}\">",
            self.count,
            self.items.len()
        );
        for (item, used) in self.items.iter().zip(&self.used) {
            out.push_str(if *used { item } else { "<si><t/></si>" });
        }
        out.push_str("</sst>");
        out
    }
}

fn write_text(out: &mut String, text: &str) {
    let spaced = text.starts_with(char::is_whitespace)
        || text.ends_with(char::is_whitespace)
        || text.contains('\n');
    out.push_str(if spaced {
        "<t xml:space=\"preserve\">"
    } else {
        "<t>"
    });
    escape_into(&encode_text(text), out);
    out.push_str("</t>");
}

/// Builds the file. `package` is the one the workbook was read from.
pub fn write(
    book: &Workbook,
    package: Option<&Package>,
    media: &MediaStore,
) -> Result<(Vec<u8>, Vec<String>)> {
    let fresh;
    let package = match package {
        Some(package) => package,
        None => {
            fresh = template()?;
            &fresh
        }
    };
    let mut warnings = Vec::new();
    let main = package.main_part()?;
    let mut root = package.read_xml(&main)?;
    let mut rels = package.relationships(&main)?;
    let mut types = package.content_types()?;
    let mut changes = Changes::new();
    let mut out = Output {
        package,
        changes: &mut changes,
        types: &mut types,
    };
    let state = &book.state;

    let changed: Vec<bool> = state
        .sheets
        .iter()
        .enumerate()
        .map(|(i, s)| {
            if s.foreign {
                return false;
            }
            let same = book.loaded.iter().any(|l| Arc::ptr_eq(l, s));
            // Two selected tabs would make other programs edit both sheets at once.
            !same || s.part.is_none() || is_selected(s) != (i == state.active)
        })
        .collect();

    // Styles
    let mut used = vec![false; book.styles.len()];
    for sheet in &state.sheets {
        let mut mark = |s: u32| {
            if let Some(u) = used.get_mut(s as usize) {
                *u = true;
            }
        };
        sheet
            .rows
            .values()
            .flat_map(|l| &l.0)
            .for_each(|c| mark(c.1.style));
        sheet
            .row_info
            .values()
            .filter_map(|i| i.style)
            .for_each(&mut mark);
        sheet
            .cols
            .iter()
            .filter_map(|c| c.style)
            .for_each(&mut mark);
    }
    let from_file = book.file_styles.max(1);
    let style_map = if used.iter().skip(from_file).any(|u| *u) {
        let part = match rels.of_kind("styles") {
            Some(rel) => resolve(&main, &rel.target),
            None => {
                let part = "xl/styles.xml".to_owned();
                rels.ensure("styles", "/xl/styles.xml", false);
                let source = template()?;
                out.put(&part, source.read_text(&part)?);
                out.types.set_override(&part, &format!("{TYPE}.styles+xml"));
                part
            }
        };
        let mut sheet = match out.changes.get(&part) {
            Some(Some(bytes)) => nex_core::xml::parse(&String::from_utf8_lossy(bytes))?,
            _ => package.read_xml(&part)?,
        };
        let map = styles::write(&mut sheet, &book.styles, from_file, &used);
        out.put(&part, format!("{DECLARATION}{}", sheet.to_xml()));
        map
    } else {
        (0..book.styles.len() as u32).collect()
    };

    // Sheets
    let strings_part = rels
        .of_kind("sharedStrings")
        .map(|r| resolve(&main, &r.target));
    let mut strings = Strings::read(package, strings_part.as_deref())?;
    let old_sheets: Vec<Element> = root
        .child("sheets")
        .map(|e| e.elements().cloned().collect())
        .unwrap_or_default();
    let mut list = Element::new("sheets");
    let mut comments_moved = false;
    for (i, sheet) in state.sheets.iter().enumerate() {
        let part = match &sheet.part {
            Some(part) => part.to_string(),
            None => out.free_name("xl/worksheets/sheet", ".xml"),
        };
        if changed[i] {
            let xml = sheet_part(&mut out, book, i, &part, &style_map, &mut strings, media)?;
            out.put(&part, xml);
            out.types
                .set_override(&part, &format!("{TYPE}.worksheet+xml"));
            if !sheet.shifts.is_empty() {
                comments_moved |= move_comments(&mut out, &part, sheet)?;
            }
        } else {
            // Count what this sheet refers to, so that its strings are kept.
            for (_, cell) in sheet.rows.values().flat_map(|l| &l.0) {
                if let (Value::Text(text), None) = (&cell.value, &cell.formula) {
                    strings.index(text, rich_text(cell.rich.as_deref()));
                }
            }
        }
        let known = old_sheets.iter().find(|e| {
            let target = e
                .attr("r:id")
                .and_then(|id| rels.get(id))
                .map(|r| resolve(&main, &r.target));
            target.as_deref() == sheet.part.as_deref() && sheet.part.is_some()
        });
        let mut entry = match known {
            Some(e) => e.clone(),
            None => Element::new("sheet")
                .with("name", "")
                .with("sheetId", sheet.id)
                .with("r:id", rels.ensure("worksheet", &format!("/{part}"), false)),
        };
        entry.set_attr("name", &sheet.name);
        entry.attrs.retain(|(n, _)| n != "state");
        match sheet.visibility {
            Visibility::Visible => {}
            Visibility::Hidden => entry.set_attr("state", "hidden"),
            Visibility::VeryHidden => entry.set_attr("state", "veryHidden"),
        }
        list = list.push(entry);
    }
    let _ = comments_moved;
    if strings_part.is_some() || !strings.items.is_empty() {
        let part = strings_part.unwrap_or_else(|| {
            rels.ensure("sharedStrings", "/xl/sharedStrings.xml", false);
            "xl/sharedStrings.xml".into()
        });
        // Untouched files keep their part byte for byte.
        if changed.contains(&true) || state.sheets.len() != book.loaded.len() {
            out.put(&part, strings.to_xml());
            out.types
                .set_override(&part, &format!("{TYPE}.sharedStrings+xml"));
        }
    }

    // Relationships of removed sheets go, and with them everything only they used.
    let ids: Vec<String> = list
        .elements()
        .filter_map(|e| e.attr("r:id"))
        .map(str::to_owned)
        .collect();
    let sheet_kinds = [
        "worksheet",
        "chartsheet",
        "dialogsheet",
        "xlMacrosheet",
        "xlIntlMacrosheet",
    ];
    rels.items.retain(|r| {
        let kind = r.kind.rsplit('/').next().unwrap_or_default();
        !sheet_kinds.contains(&kind) || ids.contains(&r.id)
    });
    // The calculation order is rebuilt by the program that opens the file.
    rels.items.retain(|r| !r.kind.ends_with("/calcChain"));

    write_workbook(&mut root, book, list);
    out.put(&main, format!("{DECLARATION}{}", root.to_xml()));
    out.put(&rels_name(&main), rels.to_xml());
    let names_changed = book.loaded.len() != state.sheets.len()
        || book
            .loaded
            .iter()
            .zip(&state.sheets)
            .any(|(a, b)| a.name != b.name);
    if names_changed {
        forget_titles(&mut out)?;
    }
    package.prune(&mut changes, &mut types)?;
    changes.insert(
        "[Content_Types].xml".into(),
        Some(types.to_xml().into_bytes()),
    );
    let lost = state
        .sheets
        .iter()
        .flat_map(|s| &s.objects)
        .filter(|o| o.anchor.is_none() && matches!(o.body, Body::Other(_)))
        .count();
    if lost > 0 {
        warnings.push(format!("{lost} object(s) could not be saved."));
    }
    Ok((package.save(changes)?, warnings))
}

fn rich_text(rich: Option<&Rich>) -> Option<&str> {
    match rich {
        Some(Rich::Text(xml)) => Some(xml),
        _ => None,
    }
}

fn is_selected(sheet: &Sheet) -> bool {
    sheet
        .extras
        .iter()
        .find(|e| e.name == "sheetViews")
        .and_then(|e| e.child("sheetView"))
        .is_some_and(|v| matches!(v.attr("tabSelected"), Some("1" | "true")))
}

/// The document properties list sheet names. The program that saves next lists them again.
fn forget_titles(out: &mut Output) -> Result<()> {
    let part = "docProps/app.xml";
    if !out.package.contains(part) {
        return Ok(());
    }
    let mut root = out.package.read_xml(part)?;
    root.children
        .retain(|n| !matches!(n, Node::Element(e) if matches!(e.name.as_str(), "TitlesOfParts" | "HeadingPairs")));
    out.put(part, format!("{DECLARATION}{}", root.to_xml()));
    Ok(())
}

fn write_workbook(root: &mut Element, book: &Workbook, list: Element) {
    let state = &book.state;
    match root.child_mut("sheets") {
        Some(sheets) => *sheets = list,
        None => root.children.push(Node::Element(list)),
    }
    let mut names = Element::new("definedNames");
    for name in state
        .names
        .iter()
        .filter(|n| &*n.name != "_xlnm._FilterDatabase")
    {
        let mut e = Element::new("definedName").with("name", &name.name);
        if let Some(id) = name.sheet {
            let Some(at) = state.sheets.iter().position(|s| s.id == id) else {
                continue;
            };
            e.set_attr("localSheetId", at);
        }
        if name.hidden {
            e.set_attr("hidden", 1);
        }
        e.attrs.extend(name.kept.iter().cloned());
        names = names.push(e.text(&stored(&name.formula)));
    }
    for (i, sheet) in state.sheets.iter().enumerate() {
        if let Some(f) = &sheet.filter {
            let text = format!(
                "{}!${}${}:${}${}",
                refs::quote_sheet(&sheet.name),
                column_name(f.area.c1),
                f.area.r1 + 1,
                column_name(f.area.c2),
                f.area.r2 + 1
            );
            names = names.push(
                Element::new("definedName")
                    .with("name", "_xlnm._FilterDatabase")
                    .with("localSheetId", i)
                    .with("hidden", 1)
                    .text(&text),
            );
        }
    }
    root.children
        .retain(|n| !matches!(n, Node::Element(e) if e.name == "definedNames"));
    let after = |root: &Element, before: &[&str]| {
        root.children
            .iter()
            .rposition(|n| matches!(n, Node::Element(e) if before.contains(&e.name.as_str())))
            .map_or(root.children.len(), |i| i + 1)
    };
    if !names.children.is_empty() {
        let at = after(root, &["sheets", "functionGroups", "externalReferences"]);
        root.children.insert(at, Node::Element(names));
    }
    if root.child("calcPr").is_none() {
        let at = after(
            root,
            &[
                "sheets",
                "functionGroups",
                "externalReferences",
                "definedNames",
            ],
        );
        root.children.insert(
            at,
            Node::Element(Element::new("calcPr").with("calcId", 191_029)),
        );
    }
    if let Some(calc) = root.child_mut("calcPr") {
        calc.set_attr("fullCalcOnLoad", 1);
    }
    if let Some(Node::Element(view)) = root
        .child_mut("bookViews")
        .and_then(|v| v.children.first_mut())
    {
        view.set_attr("activeTab", state.active);
        view.attrs.retain(|(n, _)| n != "firstSheet");
    }
}

/// The formula as files store it. Formulas that are only kept have their original text.
fn stored(formula: &crate::formula::Formula) -> String {
    if formula.is_calculated() {
        add_prefixes(&formula.text)
    } else {
        formula.text.clone()
    }
}

#[allow(clippy::too_many_arguments, reason = "one step of writing a workbook")]
fn sheet_part(
    out: &mut Output,
    book: &Workbook,
    index: usize,
    part: &str,
    styles: &[u32],
    strings: &mut Strings,
    media: &MediaStore,
) -> Result<String> {
    let sheet = &book.state.sheets[index];
    let mut extras: Vec<Element> = (*sheet.extras).clone();

    // Objects
    let mut rels: Relationships = out.package.relationships(part)?;
    let drawing = extras
        .iter()
        .find(|e| e.name == "drawing")
        .and_then(|e| e.attr("r:id"))
        .and_then(|id| rels.get(id))
        .map(|r| resolve(part, &r.target));
    let loaded = book.loaded.iter().find(|l| l.id == sheet.id);
    let same_objects = loaded.map_or(sheet.objects.is_empty(), |l| {
        l.objects.len() == sheet.objects.len()
            && l.objects
                .iter()
                .zip(&sheet.objects)
                .all(|(a, b)| Arc::ptr_eq(a, b))
    });
    if !same_objects {
        let target = match drawing {
            Some(target) => target,
            None => {
                let target = out.free_name("xl/drawings/drawing", ".xml");
                extras.push(
                    Element::new("drawing")
                        .with("r:id", rels.ensure("drawing", &format!("/{target}"), false)),
                );
                target
            }
        };
        drawing::write(out, &target, book, index, media)?;
        out.put(&rels_name(part), rels.to_xml());
    }

    // Views
    if !extras.iter().any(|e| e.name == "sheetViews") {
        extras.push(
            Element::new("sheetViews").push(Element::new("sheetView").with("workbookViewId", 0)),
        );
    }
    if !extras.iter().any(|e| e.name == "sheetFormatPr") {
        extras.push(Element::new("sheetFormatPr").with("defaultRowHeight", sheet.default_height));
    }
    let filtering = sheet
        .filter
        .as_ref()
        .is_some_and(|f| !f.columns.is_empty() || !f.kept.is_empty());
    if filtering && !extras.iter().any(|e| e.name == "sheetPr") {
        extras.push(Element::new("sheetPr"));
    }
    for e in &mut extras {
        match e.name.as_str() {
            "sheetViews" => {
                if let Some(view) = e.child_mut("sheetView") {
                    write_view(view, sheet, index == book.state.active);
                }
            }
            "sheetPr" => {
                e.attrs.retain(|(n, _)| n != "filterMode");
                if filtering {
                    e.set_attr("filterMode", 1);
                }
            }
            _ => {}
        }
    }

    let mut xml = String::with_capacity(sheet.rows.len() * 64 + 1024);
    xml.push_str(DECLARATION);
    let mut root = Element {
        name: "worksheet".into(),
        attrs: (*sheet.attrs).clone(),
        children: Vec::new(),
    };
    for (name, value) in [("xmlns", S), ("xmlns:r", R)] {
        if root.attr(name).is_none() {
            root.set_attr(name, value);
        }
    }
    let open = root.to_xml();
    xml.push_str(open.trim_end_matches("/>"));
    xml.push('>');

    // Unknown elements stay behind the one they followed.
    let mut ranked = Vec::new();
    let mut rank = 0;
    for e in &extras {
        rank = ORDER.iter().position(|n| *n == e.name).unwrap_or(rank);
        ranked.push((rank, e));
    }
    ranked.sort_by_key(|r| r.0);
    let mut extras = ranked.into_iter().peekable();
    for (i, name) in ORDER.iter().enumerate() {
        match *name {
            "dimension" => {
                let (rows, cols) = (sheet.last_row().max(1), sheet.width_used.max(1));
                let first = sheet.rows.get_min().map_or(0, |(r, _)| *r);
                let _ = write!(
                    xml,
                    "<dimension ref=\"{}:{}\"/>",
                    cell_name(first, 0),
                    cell_name(rows - 1, cols - 1)
                );
            }
            "cols" => write_cols(&mut xml, sheet, styles),
            "sheetData" => write_rows(&mut xml, sheet, styles, strings),
            "autoFilter" => write_filter(&mut xml, sheet),
            "mergeCells" if !sheet.merges.is_empty() => {
                let _ = write!(xml, "<mergeCells count=\"{}\">", sheet.merges.len());
                for m in sheet.merges.iter() {
                    let _ = write!(xml, "<mergeCell ref=\"{m}\"/>");
                }
                xml.push_str("</mergeCells>");
            }
            _ => {}
        }
        while let Some((_, e)) = extras.next_if(|(rank, _)| *rank == i) {
            // Without children these are not valid.
            let emptied = e.children.is_empty()
                && matches!(
                    e.name.as_str(),
                    "hyperlinks" | "dataValidations" | "conditionalFormatting" | "ignoredErrors"
                );
            if !emptied {
                e.write(&mut xml);
            }
        }
    }
    xml.push_str("</worksheet>");
    Ok(xml)
}

fn write_view(view: &mut Element, sheet: &Sheet, active: bool) {
    view.attrs
        .retain(|(n, _)| !matches!(n.as_str(), "tabSelected" | "showGridLines"));
    if active {
        view.set_attr("tabSelected", 1);
    }
    if !sheet.grid_lines {
        view.set_attr("showGridLines", 0);
    }
    let old = view
        .child("pane")
        .filter(|p| matches!(p.attr("state"), Some("frozen" | "frozenSplit")))
        .map(|p| {
            let split = |n: &str| p.attr_f64(n).unwrap_or(0.0).max(0.0) as u32;
            (split("ySplit"), split("xSplit"))
        });
    if old.unwrap_or((0, 0)) == sheet.freeze {
        return;
    }
    view.children.retain(
        |n| !matches!(n, Node::Element(e) if matches!(e.name.as_str(), "pane" | "selection")),
    );
    let (rows, cols) = sheet.freeze;
    if (rows, cols) == (0, 0) {
        return;
    }
    let mut pane = Element::new("pane");
    if cols > 0 {
        pane.set_attr("xSplit", cols);
    }
    if rows > 0 {
        pane.set_attr("ySplit", rows);
    }
    let place = match (rows > 0, cols > 0) {
        (true, true) => "bottomRight",
        (true, false) => "bottomLeft",
        _ => "topRight",
    };
    pane.set_attr("topLeftCell", cell_name(rows, cols));
    pane.set_attr("activePane", place);
    pane.set_attr("state", "frozen");
    view.children.insert(0, Node::Element(pane));
    view.children.insert(
        1,
        Node::Element(Element::new("selection").with("pane", place)),
    );
}

fn write_cols(xml: &mut String, sheet: &Sheet, styles: &[u32]) {
    if sheet.cols.is_empty() {
        return;
    }
    xml.push_str("<cols>");
    for c in &sheet.cols {
        let _ = write!(
            xml,
            "<col min=\"{}\" max=\"{}\" width=\"{}\"",
            c.first + 1,
            c.last.min(MAX_COLS - 1) + 1,
            c.width.unwrap_or(sheet.default_width)
        );
        if let Some(s) = c.style {
            let _ = write!(xml, " style=\"{}\"", styles[s as usize]);
        }
        if c.hidden {
            xml.push_str(" hidden=\"1\"");
        }
        if c.width.is_some() {
            xml.push_str(" customWidth=\"1\"");
        }
        write_outline(xml, c.outline);
        xml.push_str("/>");
    }
    xml.push_str("</cols>");
}

fn write_outline(xml: &mut String, outline: crate::sheet::Outline) {
    if outline.level > 0 {
        let _ = write!(xml, " outlineLevel=\"{}\"", outline.level);
    }
    if outline.collapsed {
        xml.push_str(" collapsed=\"1\"");
    }
}

fn write_rows(xml: &mut String, sheet: &Sheet, styles: &[u32], strings: &mut Strings) {
    let mut rows: Vec<u32> = sheet
        .rows
        .keys()
        .chain(sheet.row_info.keys())
        .chain(sheet.filtered.iter())
        .copied()
        .collect();
    rows.sort_unstable();
    rows.dedup();
    if rows.is_empty() {
        xml.push_str("<sheetData/>");
        return;
    }
    xml.push_str("<sheetData>");
    for row in rows.into_iter().filter(|r| *r < MAX_ROWS) {
        let info = sheet.row_info.get(&row).copied().unwrap_or_default();
        let _ = write!(xml, "<row r=\"{}\"", row + 1);
        if let Some(s) = info.style {
            let _ = write!(xml, " s=\"{}\" customFormat=\"1\"", styles[s as usize]);
        }
        if let Some(h) = info.height {
            let _ = write!(xml, " ht=\"{h}\"");
            if info.custom {
                xml.push_str(" customHeight=\"1\"");
            }
        }
        if info.hidden || sheet.filtered.contains(&row) {
            xml.push_str(" hidden=\"1\"");
        }
        write_outline(xml, info.outline);
        let Some(line) = sheet.rows.get(&row).filter(|l| !l.0.is_empty()) else {
            xml.push_str("/>");
            continue;
        };
        xml.push('>');
        for (col, cell) in &line.0 {
            let _ = write!(xml, "<c r=\"{}\"", cell_name(row, *col));
            if cell.style != 0 {
                let _ = write!(xml, " s=\"{}\"", styles[cell.style as usize]);
            }
            if let Some(Rich::Value(vm)) = cell.rich.as_deref() {
                let _ = write!(xml, " vm=\"{vm}\"");
            }
            if let Some((_, cm)) = cell
                .formula
                .iter()
                .flat_map(|f| &f.kept)
                .find(|(n, _)| n == "cm")
            {
                let _ = write!(xml, " cm=\"{cm}\"");
            }
            let shared = match (&cell.value, &cell.formula) {
                (Value::Text(text), None) => {
                    Some(strings.index(text, rich_text(cell.rich.as_deref())))
                }
                _ => None,
            };
            xml.push_str(match (&cell.value, shared) {
                (_, Some(_)) => " t=\"s\"",
                (Value::Text(_), None) => " t=\"str\"",
                (Value::Bool(_), _) => " t=\"b\"",
                (Value::Error(_), _) => " t=\"e\"",
                _ => "",
            });
            if cell.value.is_empty() && cell.formula.is_none() {
                xml.push_str("/>");
                continue;
            }
            xml.push('>');
            if let Some(f) = &cell.formula {
                xml.push_str("<f");
                for (name, value) in f.kept.iter().filter(|(n, _)| n != "cm") {
                    let _ = write!(xml, " {name}=\"");
                    escape_into(value, xml);
                    xml.push('"');
                }
                xml.push('>');
                escape_into(&stored(f), xml);
                xml.push_str("</f>");
            }
            match (&cell.value, shared) {
                (_, Some(index)) => {
                    let _ = write!(xml, "<v>{index}</v>");
                }
                (Value::Text(t), None) => {
                    xml.push_str("<v>");
                    escape_into(&encode_text(t), xml);
                    xml.push_str("</v>");
                }
                (Value::Number(n), _) => {
                    // Plain digits where that is short, otherwise with an exponent.
                    let plain = *n == 0.0 || (1e-5..1e17).contains(&n.abs());
                    let _ = if plain {
                        write!(xml, "<v>{n}</v>")
                    } else {
                        write!(xml, "<v>{n:E}</v>")
                    };
                }
                (Value::Bool(b), _) => {
                    let _ = write!(xml, "<v>{}</v>", u8::from(*b));
                }
                (Value::Error(e), _) => {
                    let _ = write!(xml, "<v>{}</v>", e.as_str());
                }
                (Value::Empty, _) => {}
            }
            xml.push_str("</c>");
        }
        xml.push_str("</row>");
    }
    xml.push_str("</sheetData>");
}

fn write_filter(xml: &mut String, sheet: &Sheet) {
    let Some(filter) = &sheet.filter else { return };
    let mut columns: Vec<(u32, Element)> = filter
        .columns
        .iter()
        .map(|(id, texts)| {
            let mut filters = Element::new("filters");
            if texts.iter().any(String::is_empty) {
                filters.set_attr("blank", 1);
            }
            for text in texts.iter().filter(|t| !t.is_empty()) {
                filters = filters.push(Element::new("filter").with("val", text));
            }
            (
                *id,
                Element::new("filterColumn").with("colId", id).push(filters),
            )
        })
        .collect();
    columns.extend(filter.kept.iter().map(|e| {
        (
            e.attr("colId").and_then(|v| v.parse().ok()).unwrap_or(0),
            e.clone(),
        )
    }));
    columns.sort_by_key(|c| c.0);
    let mut e = Element::new("autoFilter").with("ref", filter.area);
    e.children = columns.into_iter().map(|c| Node::Element(c.1)).collect();
    e.write(xml);
}

/// Comments live in parts of their own that name the cell they belong to.
fn move_comments(out: &mut Output, part: &str, sheet: &Sheet) -> Result<bool> {
    let rels = out.package.relationships(part)?;
    let mut moved = false;
    for rel in &rels.items {
        let kind = rel.kind.rsplit('/').next().unwrap_or_default();
        let target = resolve(part, &rel.target);
        if rel.external || !out.package.contains(&target) {
            continue;
        }
        if matches!(kind, "comments" | "threadedComment") {
            let mut root = out.package.read_xml(&target)?;
            move_refs(&mut root, sheet);
            out.put(&target, format!("{DECLARATION}{}", root.to_xml()));
            moved = true;
        } else if kind == "vmlDrawing" {
            // Old drawings are not always valid XML, so only the two numbers are replaced.
            let text = out.package.read_text(&target)?;
            out.put(&target, move_vml(&text, sheet));
            moved = true;
        }
    }
    Ok(moved)
}

fn moved(sheet: &Sheet, rows: bool, index: u32) -> Option<u32> {
    sheet
        .shifts
        .iter()
        .filter(|s| s.rows == rows)
        .try_fold(index, |i, s| s.index(i))
}

fn move_refs(e: &mut Element, sheet: &Sheet) {
    e.children.retain_mut(|n| {
        let Node::Element(child) = n else { return true };
        if matches!(child.name.as_str(), "comment" | "threadedComment")
            && let Some((row, col)) = child.attr("ref").and_then(crate::address::parse_cell)
        {
            match (moved(sheet, true, row), moved(sheet, false, col)) {
                (Some(r), Some(c)) => child.set_attr("ref", cell_name(r, c)),
                _ => return false,
            }
        }
        move_refs(child, sheet);
        true
    });
}

fn move_vml(text: &str, sheet: &Sheet) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find("<v:shape ") {
        out.push_str(&rest[..at]);
        let end = rest[at..]
            .find("</v:shape>")
            .map_or(rest.len(), |e| at + e + 10);
        let shape = &rest[at..end];
        rest = &rest[end..];
        let number = |tag: &str| {
            let start = shape.find(&format!("<x:{tag}>"))? + tag.len() + 4;
            let stop = start + shape[start..].find('<')?;
            Some((start, stop, shape[start..stop].trim().parse::<u32>().ok()?))
        };
        let (Some(row), Some(col)) = (number("Row"), number("Column")) else {
            out.push_str(shape);
            continue;
        };
        let (Some(r), Some(c)) = (moved(sheet, true, row.2), moved(sheet, false, col.2)) else {
            continue;
        };
        let mut edits = [(row.0, row.1, r), (col.0, col.1, c)];
        edits.sort_unstable();
        let mut done = 0;
        for (start, stop, value) in edits {
            out.push_str(&shape[done..start]);
            let _ = write!(out, "{value}");
            done = stop;
        }
        out.push_str(&shape[done..]);
    }
    out.push_str(rest);
    out
}
