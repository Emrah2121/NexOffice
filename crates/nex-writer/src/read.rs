//! DOCX to model.

use std::collections::{BTreeMap, BTreeSet};

use nex_core::opc::{Relationships, resolve};
use nex_core::units::{emu_to_pt, twips_to_pt};
use nex_core::xml::{Element, Token, XmlReader};
use nex_core::{Error, MediaStore, Package, Result};
use serde_json::{Value, json};

use crate::model::{HeaderFooter, HfParagraph, Mark, Node, WriterFile};
use crate::props::{Fonts, PPR_ORDER, ParaProps, hex_color, read_page, run_marks, sort_children};
use crate::styles::{Styles, read_fonts, read_numbering, read_styles};
use crate::template;

pub(crate) struct Context<'a> {
    pub package: &'a Package,
    pub part: String,
    pub rels: Relationships,
    pub fonts: Fonts,
    media: &'a mut MediaStore,
    styles: Styles,
    lists: BTreeMap<String, Vec<crate::ListLevel>>,
    placeholders: BTreeSet<String>,
    notes: BTreeSet<String>,
}

/// Reads a DOCX package. The second value lists things the user should know about.
pub fn read_docx(package: &Package, media: &mut MediaStore) -> Result<(WriterFile, Vec<String>)> {
    let part = package.main_part()?;
    let rels = package.relationships(&part)?;
    let related = |kind: &str| rels.of_kind(kind).map(|r| resolve(&part, &r.target));
    let fonts = read_fonts(package, related("theme").as_deref());
    let mut styles = match related("styles") {
        Some(name) if package.contains(&name) => read_styles(&package.read_xml(&name)?, &fonts),
        _ => read_styles(&Element::new("w:styles"), &fonts),
    };
    add_missing_styles(&mut styles)?;
    let lists = match related("numbering") {
        Some(name) if package.contains(&name) => read_numbering(&package.read_xml(&name)?),
        _ => BTreeMap::new(),
    };
    let text = package.read_text(&part)?;
    let mut ctx = Context {
        package,
        part,
        rels,
        fonts,
        media,
        styles,
        lists,
        placeholders: BTreeSet::new(),
        notes: BTreeSet::new(),
    };

    let mut blocks = Vec::new();
    let mut sections: Vec<Element> = Vec::new();
    let mut reader = XmlReader::new(&text);
    let mut in_body = false;
    loop {
        match reader.next_token()? {
            Token::Open { element, empty } => match element.name.as_str() {
                "w:document" => {}
                "w:body" => in_body = !empty,
                _ if !in_body => reader.skip(empty)?,
                _ => {
                    let element = reader.finish(element, empty)?;
                    if element.name == "w:sectPr" {
                        sections.push(element);
                    } else {
                        if let Some(sect) = element.path(&["w:pPr", "w:sectPr"]) {
                            sections.push(sect.clone());
                        }
                        ctx.block(&element, &mut blocks);
                    }
                }
            },
            Token::Close(name) if name == "w:body" => in_body = false,
            Token::End => break,
            _ => {}
        }
    }
    if text.is_empty() {
        return Err(Error::malformed("the document part is empty"));
    }
    if blocks.is_empty() {
        blocks.push(Node::new("paragraph"));
    }

    let page = sections.last().map(read_page).unwrap_or_default();
    let header = ctx.header_footer(&sections, "w:headerReference");
    let footer = ctx.header_footer(&sections, "w:footerReference");
    let mut warnings: Vec<String> = Vec::new();
    if !ctx.placeholders.is_empty() {
        let list: Vec<String> = ctx.placeholders.iter().cloned().collect();
        warnings.push(format!(
            "Shown as placeholders and kept when you save: {}.",
            list.join(", ")
        ));
    }
    if sections.len() > 1 {
        warnings.push(format!(
            "The document has {} sections. Page settings here apply to the last one; the others are kept.",
            sections.len()
        ));
    }
    warnings.extend(ctx.notes.iter().cloned());
    let file = WriterFile {
        doc: Node::new("doc").containing(blocks),
        page,
        header,
        footer,
        default_style: ctx.styles.default_id.clone(),
        styles: ctx.styles.list,
        lists: ctx.lists,
        sections: sections.len().max(1),
    };
    Ok((file, warnings))
}

/// Offers the usual headings even if the file does not define them. They are added on save.
fn add_missing_styles(styles: &mut Styles) -> Result<()> {
    let package = template::package()?;
    let ours = read_styles(&package.read_xml("word/styles.xml")?, &Fonts::default());
    for style in ours.list {
        let known = styles
            .list
            .iter()
            .any(|s| s.id == style.id || s.name.eq_ignore_ascii_case(&style.name));
        if !known {
            styles.list.push(style);
        }
    }
    Ok(())
}

pub(crate) fn opaque(kind: &str, element: &Element, label: &str) -> Node {
    let mut node = Node::new(kind)
        .with("xml", element.to_xml())
        .with("label", label);
    if !label.is_empty() {
        let text: String = visible_text(element).chars().take(400).collect();
        node.set("text", text);
    }
    node
}

fn visible_text(element: &Element) -> String {
    let mut out = String::new();
    fn walk(e: &Element, out: &mut String) {
        for child in e.elements() {
            match child.name.as_str() {
                "w:t" | "m:t" | "a:t" | "w:delText" => out.push_str(&child.text_content()),
                "w:tab" => out.push(' '),
                "w:instrText" | "mc:Fallback" => {}
                _ => {
                    walk(child, out);
                    if child.name == "w:p" {
                        out.push('\n');
                    }
                }
            }
        }
    }
    walk(element, &mut out);
    out.trim().to_owned()
}

impl Context<'_> {
    fn placeholder(&mut self, kind: &str, element: &Element, label: &str) -> Node {
        if !label.is_empty() {
            self.placeholders.insert(label.to_lowercase());
        }
        opaque(kind, element, label)
    }

    fn block(&mut self, element: &Element, out: &mut Vec<Node>) {
        match element.name.as_str() {
            "w:p" => out.push(self.paragraph(element)),
            "w:tbl" => {
                let table = self.table(element);
                out.push(table);
            }
            "w:sdt" => {
                let is_toc = element
                    .path(&["w:sdtPr", "w:docPartObj", "w:docPartGallery"])
                    .and_then(|e| e.attr("w:val"))
                    == Some("Table of Contents");
                let label = if is_toc {
                    "Table of contents"
                } else {
                    "Content control"
                };
                out.push(self.placeholder("opaque_block", element, label));
            }
            "w:altChunk" => {
                out.push(self.placeholder("opaque_block", element, "Embedded document"))
            }
            _ => out.push(opaque("opaque_block", element, "")),
        }
    }

    fn paragraph(&mut self, element: &Element) -> Node {
        let mut node = Node::new("paragraph");
        if let Some(ppr) = element.child("w:pPr") {
            let mut rest = ppr.clone();
            if let Some(sect) = ppr.child("w:sectPr") {
                node.set("sect", sect.to_xml());
                crate::props::remove(&mut rest, "w:sectPr");
            }
            let mut props = ParaProps::read(&rest);
            // Keep the raw element only if the attributes cannot rebuild it.
            let mut rebuilt = Element::new("w:pPr");
            props.apply(&mut rebuilt, &|id| Some(id.to_owned()));
            sort_children(&mut rebuilt, PPR_ORDER);
            if rebuilt != rest {
                node.set("ppr", rest.to_xml());
            }
            if props.list.is_none()
                && let Some(style) = &props.style
            {
                props.list = self.styles.numbering.get(style).cloned();
                if props.list.is_some() {
                    node.set("listFromStyle", true);
                }
            }
            props.write_to_node(&mut node);
        }
        let children: Vec<&Element> = element.elements().filter(|e| e.name != "w:pPr").collect();
        let mut at = 0;
        while at < children.len() {
            if let Some((link, result, next)) = link_field(&children[at..]) {
                for run in &children[at + result.0..at + result.1] {
                    self.run(run, std::slice::from_ref(&link), &mut node.content);
                }
                at += next;
            } else {
                self.inline(children[at], &[], &mut node.content);
                at += 1;
            }
        }
        node
    }

    fn inline(&mut self, element: &Element, marks: &[Mark], out: &mut Vec<Node>) {
        match element.name.as_str() {
            "w:r" => self.run(element, marks, out),
            "w:hyperlink" => {
                let href = match element.attr("r:id").and_then(|id| self.rels.get(id)) {
                    Some(rel) => {
                        let anchor = element
                            .attr("w:anchor")
                            .map(|a| format!("#{a}"))
                            .unwrap_or_default();
                        format!("{}{anchor}", rel.target)
                    }
                    None => format!("#{}", element.attr("w:anchor").unwrap_or_default()),
                };
                let mut link = Mark::new("link").with("href", href);
                if let Some(tip) = element.attr("w:tooltip") {
                    link = link.with("title", tip);
                }
                let mut marks = marks.to_vec();
                marks.push(link);
                for child in element.elements() {
                    self.inline(child, &marks, out);
                }
            }
            "w:ins" => {
                let mut wrapper = element.clone();
                wrapper.children.clear();
                let mut marks = marks.to_vec();
                marks.push(Mark::new("inserted").with("xml", wrapper.to_xml()));
                self.notes.insert(
                    "The document has tracked changes. They are kept, but cannot be accepted or rejected here."
                        .into(),
                );
                for child in element.elements() {
                    self.inline(child, &marks, out);
                }
            }
            "w:del" | "w:moveFrom" => {
                let node = self.placeholder("opaque", element, "Deleted text");
                out.push(node);
            }
            "w:proofErr" => {}
            "w:fldSimple" => {
                let node = self.placeholder("opaque", element, "Field");
                out.push(node);
            }
            "m:oMath" | "m:oMathPara" => {
                let node = self.placeholder("opaque", element, "Equation");
                out.push(node);
            }
            "w:sdt" => {
                let node = self.placeholder("opaque", element, "Content control");
                out.push(node);
            }
            "w:smartTag" | "w:moveTo" | "w:customXml" | "mc:AlternateContent" => {
                let node = self.placeholder("opaque", element, "Special content");
                out.push(node);
            }
            // Bookmarks, comment anchors and the like have no visible form.
            _ => out.push(opaque("opaque", element, "")),
        }
    }

    fn run(&mut self, run: &Element, outer: &[Mark], out: &mut Vec<Node>) {
        let rpr = run.child("w:rPr");
        let mut marks = run_marks(rpr, &self.fonts);
        marks.extend_from_slice(outer);
        let mut text = String::new();
        for child in run.elements() {
            let node = match child.name.as_str() {
                "w:rPr" | "w:lastRenderedPageBreak" => continue,
                "w:t" => {
                    text.push_str(&child.text_content().replace(['\n', '\r'], " "));
                    continue;
                }
                "w:tab" => {
                    text.push('\t');
                    continue;
                }
                "w:noBreakHyphen" => {
                    text.push('\u{2011}');
                    continue;
                }
                "w:softHyphen" => {
                    text.push('\u{ad}');
                    continue;
                }
                "w:cr" => Node::new("hard_break"),
                "w:br" => match child.attr("w:type") {
                    Some("page") => Node::new("page_break"),
                    Some("column") => opaque("opaque", &wrap(rpr, child), "Column break"),
                    _ => Node::new("hard_break"),
                },
                "w:drawing" => match self.image(child) {
                    Some(image) => image,
                    None => {
                        let label = if child.find("c:chart").is_some() {
                            "Chart"
                        } else {
                            "Drawing"
                        };
                        self.placeholder("opaque", &wrap(rpr, child), label)
                    }
                },
                name => {
                    let label = match name {
                        "w:fldChar" | "w:instrText" | "w:annotationRef" | "w:footnoteRef"
                        | "w:delInstrText" => "",
                        "w:footnoteReference" => "Footnote",
                        "w:endnoteReference" => "Endnote",
                        "w:commentReference" => "Comment",
                        "w:sym" => "Symbol",
                        "w:object" => "Embedded object",
                        "w:pict" | "mc:AlternateContent" => "Drawing",
                        _ => "Special content",
                    };
                    self.placeholder("opaque", &wrap(rpr, child), label)
                }
            };
            flush(&mut text, &marks, out);
            let mut node = node;
            node.marks.clone_from(&marks);
            out.push(node);
        }
        flush(&mut text, &marks, out);
    }

    fn image(&mut self, drawing: &Element) -> Option<Node> {
        let holder = drawing
            .child("wp:inline")
            .or_else(|| drawing.child("wp:anchor"))?;
        holder.path(&["a:graphic", "a:graphicData", "pic:pic"])?;
        let id = holder.find("a:blip")?.attr("r:embed")?;
        let relation = self.rels.get(id).filter(|r| !r.external)?;
        let part = resolve(&self.part, &relation.target);
        let bytes = self.package.read(&part).ok()?;
        let media = self.media.add(bytes, Some(part)).ok()?;
        let extent = holder.child("wp:extent")?;
        let alt = holder
            .child("wp:docPr")
            .and_then(|e| e.attr("descr"))
            .unwrap_or_default();
        let mut node = Node::new("image")
            .with("media", media)
            .with("width", emu_to_pt(extent.attr_f64("cx")?).max(1.0))
            .with("height", emu_to_pt(extent.attr_f64("cy")?).max(1.0))
            .with("alt", alt)
            .with("xml", drawing.to_xml());
        if holder.name == "wp:anchor" {
            node.set("floating", true);
            self.notes.insert(
                "Floating images are shown in line with the text. Their position is kept.".into(),
            );
        }
        Some(node)
    }

    fn table(&mut self, table: &Element) -> Node {
        let grid: Vec<f64> = table
            .child("w:tblGrid")
            .map(|g| {
                g.elements()
                    .filter(|e| e.name == "w:gridCol")
                    .map(|e| e.attr_f64("w:w").unwrap_or(0.0))
                    .collect()
            })
            .unwrap_or_default();
        let mut rows: Vec<Node> = Vec::new();
        // Grid column to the position of the cell that a vertical merge continues.
        let mut merges: BTreeMap<usize, (usize, usize)> = BTreeMap::new();
        let mut bordered = false;
        let mut sources = Vec::new();
        collect_rows(table, &mut sources);
        if sources.len() < table.elements().filter(|e| e.name == "w:tr").count() {
            self.notes
                .insert("Content controls around table rows are removed when you save.".into());
        }
        for tr in sources {
            let mut row = Node::new("table_row");
            if let Some(trpr) = tr.child("w:trPr") {
                row.set("trpr", trpr.to_xml());
            }
            let mut column = 0usize;
            for tc in tr.elements().filter(|e| e.name == "w:tc") {
                let tcpr = tc.child("w:tcPr");
                let property = |name: &str| tcpr.and_then(|p| p.child(name));
                let span = property("w:gridSpan")
                    .and_then(|e| e.attr_f64("w:val"))
                    .unwrap_or(1.0)
                    .clamp(1.0, 63.0) as usize;
                let merge = property("w:vMerge").map(|e| e.attr("w:val") == Some("restart"));
                if merge == Some(false)
                    && let Some(&(r, c)) = merges.get(&column)
                {
                    let origin = &mut rows[r].content[c];
                    let rowspan = origin.num("rowspan").unwrap_or(1.0) as usize + 1;
                    origin.set("rowspan", rowspan);
                    column += span;
                    continue;
                }
                let mut cell = Node::new("table_cell")
                    .with("colspan", span)
                    .with("rowspan", 1);
                let widths: Vec<Value> = (column..column + span)
                    .map(|c| grid.get(c).copied().unwrap_or(0.0))
                    .map(|w| json!((w / 15.0).round()))
                    .collect();
                if widths.iter().all(|w| w.as_f64().unwrap_or(0.0) > 0.0) {
                    cell.set("colwidth", widths);
                }
                cell.set(
                    "background",
                    property("w:shd")
                        .and_then(|e| e.attr("w:fill"))
                        .and_then(hex_color),
                );
                cell.set(
                    "valign",
                    property("w:vAlign")
                        .and_then(|e| e.attr("w:val"))
                        .map(|v| if v == "center" { "middle" } else { v })
                        .filter(|v| matches!(*v, "middle" | "bottom")),
                );
                bordered |= property("w:tcBorders").is_some();
                if let Some(tcpr) = tcpr {
                    cell.set("tcpr", tcpr.to_xml());
                }
                for child in tc.elements().filter(|e| e.name != "w:tcPr") {
                    self.block(child, &mut cell.content);
                }
                if !cell.content.iter().any(|n| n.kind != "opaque_block") {
                    cell.content.push(Node::new("paragraph"));
                }
                if merge.is_some() {
                    merges.insert(column, (rows.len(), row.content.len()));
                } else {
                    merges.remove(&column);
                }
                row.content.push(cell);
                column += span;
            }
            rows.push(row);
        }
        // A row made only of continued cells has no cells of its own; the editor allows that.
        if rows.iter().all(|r| r.content.is_empty()) {
            let cell = Node::new("table_cell").containing(vec![Node::new("paragraph")]);
            rows = vec![Node::new("table_row").containing(vec![cell])];
        }
        let tblpr = table.child("w:tblPr");
        let styled = tblpr.is_some_and(|p| {
            p.child("w:tblBorders").is_some()
                || p.child("w:tblStyle")
                    .and_then(|s| s.attr("w:val"))
                    .is_some_and(|s| s != "TableNormal")
        });
        let mut node = Node::new("table").with("borders", bordered || styled);
        if let Some(tblpr) = tblpr {
            node.set("tblpr", tblpr.to_xml());
        }
        let width: f64 = grid.iter().sum();
        if width > 0.0 {
            node.set("width", twips_to_pt(width));
            node.set("grid", grid.clone());
        }
        node.containing(rows)
    }

    fn header_footer(&self, sections: &[Element], reference: &str) -> HeaderFooter {
        let mut result = HeaderFooter::default();
        // A section without its own header uses the previous section's.
        let Some(id) = sections.iter().rev().find_map(|s| {
            s.elements()
                .find(|e| e.name == reference && matches!(e.attr("w:type"), None | Some("default")))
                .and_then(|e| e.attr("r:id"))
        }) else {
            return result;
        };
        let Some(root) = self
            .rels
            .get(id)
            .and_then(|r| self.package.read_xml(&resolve(&self.part, &r.target)).ok())
        else {
            return result;
        };
        let other_kinds = sections.last().is_some_and(|s| {
            s.elements()
                .any(|e| e.name == reference && matches!(e.attr("w:type"), Some("first" | "even")))
        });
        result.complex = other_kinds;
        read_hf_blocks(&root, &mut result);
        result
    }
}

/// Recognises a HYPERLINK field, which some programs write instead of `w:hyperlink`.
/// Returns the link, the range of its result runs and where the field ends. Anything unusual
/// returns `None` and is kept as it is.
fn link_field(children: &[&Element]) -> Option<(Mark, (usize, usize), usize)> {
    // The single child of a run, besides its properties.
    let only = |run: &'_ Element| -> Option<Element> {
        let mut rest = run.elements().filter(|e| e.name != "w:rPr");
        let first = rest.next()?.clone();
        (run.name == "w:r" && rest.next().is_none()).then_some(first)
    };
    let kind = |run: &Element| {
        only(run)
            .filter(|e| e.name == "w:fldChar")
            .and_then(|e| e.attr("w:fldCharType").map(str::to_owned))
    };
    if kind(children.first()?)? != "begin" {
        return None;
    }
    let mut instruction = String::new();
    let mut at = 1;
    loop {
        let child = only(children.get(at)?)?;
        match child.name.as_str() {
            "w:instrText" => instruction.push_str(&child.text_content()),
            "w:fldChar" if child.attr("w:fldCharType") == Some("separate") => break,
            _ => return None,
        }
        at += 1;
    }
    let start = at + 1;
    let mut end = start;
    loop {
        let run = children.get(end)?;
        if run.name != "w:r" {
            return None;
        }
        match kind(run).as_deref() {
            Some("end") => break,
            Some(_) => return None,
            None => end += 1,
        }
    }
    let rest = instruction.trim().strip_prefix("HYPERLINK")?;
    let (mut href, mut anchor, mut tip, mut switch) = (None, None, None, None);
    // Quoted values are the odd parts of a split on quotation marks.
    for (index, part) in rest.split('"').enumerate() {
        if index % 2 == 1 {
            match switch.take() {
                None => href = Some(part.to_owned()),
                Some('l') => anchor = Some(part.to_owned()),
                Some(_) => tip = Some(part.to_owned()),
            }
        } else {
            match part.trim() {
                "" => {}
                "\\l" => switch = Some('l'),
                "\\o" => switch = Some('o'),
                _ => return None,
            }
        }
    }
    let target = match (href, anchor) {
        (Some(href), Some(anchor)) => format!("{href}#{anchor}"),
        (Some(href), None) => href,
        (None, Some(anchor)) => format!("#{anchor}"),
        (None, None) => return None,
    };
    let mut link = Mark::new("link").with("href", target);
    if let Some(tip) = tip {
        link = link.with("title", tip);
    }
    Some((link, (start, end), end + 1))
}

fn collect_rows<'e>(parent: &'e Element, out: &mut Vec<&'e Element>) {
    for child in parent.elements() {
        match child.name.as_str() {
            "w:tr" => out.push(child),
            "w:sdt" => {
                if let Some(content) = child.child("w:sdtContent") {
                    collect_rows(content, out);
                }
            }
            _ => {}
        }
    }
}

fn wrap(rpr: Option<&Element>, child: &Element) -> Element {
    let mut run = Element::new("w:r");
    if let Some(rpr) = rpr {
        run = run.push(rpr.clone());
    }
    run.push(child.clone())
}

fn flush(text: &mut String, marks: &[Mark], out: &mut Vec<Node>) {
    if text.is_empty() {
        return;
    }
    let mut node = Node::text(std::mem::take(text));
    node.marks = marks.to_vec();
    match out.last_mut() {
        Some(last) if last.kind == "text" && last.marks == node.marks => {
            if let (Some(a), Some(b)) = (last.text.as_mut(), node.text) {
                a.push_str(&b);
            }
        }
        _ => out.push(node),
    }
}

fn read_hf_blocks(parent: &Element, result: &mut HeaderFooter) {
    for child in parent.elements() {
        match child.name.as_str() {
            "w:p" => {
                let mut state = FieldState::default();
                read_hf_inline(child, &mut state, &mut result.complex);
                let align = child
                    .child("w:pPr")
                    .and_then(|p| ParaProps::read(p).align)
                    .filter(|a| a != "left");
                result.paragraphs.push(HfParagraph {
                    text: state.text,
                    align,
                });
            }
            "w:sdt" => {
                if let Some(content) = child.child("w:sdtContent") {
                    read_hf_blocks(content, result);
                }
            }
            _ => {
                result.complex = true;
                let text = visible_text(child);
                if !text.is_empty() {
                    result.paragraphs.push(HfParagraph { text, align: None });
                }
            }
        }
    }
}

#[derive(Default)]
struct FieldState {
    text: String,
    instruction: Option<String>,
    in_result: bool,
}

fn field_token(instruction: &str) -> Option<&'static str> {
    match instruction
        .split_whitespace()
        .next()?
        .to_ascii_uppercase()
        .as_str()
    {
        "PAGE" => Some("{page}"),
        "NUMPAGES" | "SECTIONPAGES" => Some("{pages}"),
        _ => None,
    }
}

fn read_hf_inline(parent: &Element, state: &mut FieldState, complex: &mut bool) {
    for child in parent.elements() {
        match child.name.as_str() {
            "w:pPr"
            | "w:rPr"
            | "w:proofErr"
            | "w:bookmarkStart"
            | "w:bookmarkEnd"
            | "w:lastRenderedPageBreak" => {}
            "w:r" | "w:hyperlink" | "w:sdtContent" | "w:smartTag" => {
                read_hf_inline(child, state, complex);
            }
            "w:sdt" => read_hf_inline(child, state, complex),
            "w:sdtPr" | "w:sdtEndPr" => {}
            "w:t" if !state.in_result => state.text.push_str(&child.text_content()),
            "w:t" => {}
            "w:tab" | "w:ptab" if !state.in_result => state.text.push('\t'),
            "w:instrText" => {
                if let Some(instruction) = &mut state.instruction {
                    instruction.push_str(&child.text_content());
                }
            }
            "w:fldSimple" => match field_token(child.attr("w:instr").unwrap_or_default()) {
                Some(token) => state.text.push_str(token),
                None => {
                    *complex = true;
                    state.text.push_str(&visible_text(child));
                }
            },
            "w:fldChar" => match child.attr("w:fldCharType") {
                Some("begin") => state.instruction = Some(String::new()),
                Some("separate") => {
                    let instruction = state.instruction.as_deref().unwrap_or_default();
                    state.in_result = field_token(instruction).is_some();
                    *complex |= !state.in_result;
                }
                Some("end") => {
                    if let Some(token) = state.instruction.take().as_deref().and_then(field_token) {
                        state.text.push_str(token);
                    }
                    state.in_result = false;
                }
                _ => {}
            },
            _ => *complex = true,
        }
    }
}
