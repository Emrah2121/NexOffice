//! Model to DOCX, by patching the original package.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use nex_core::opc::{Changes, ContentTypes, Relationships, rels_name, resolve};
use nex_core::units::{pt_to_emu, pt_to_twips};
use nex_core::xml::{self, DECLARATION, Element, Node as XmlNode, Token, XmlReader};
use nex_core::{Error, MediaStore, Package, Result};

use crate::model::{HeaderFooter, ListLevel, Mark, Node, WriterFile};
use crate::props::{
    Fonts, PPR_ORDER, ParaProps, SECT_ORDER, TCPR_ORDER, apply_page, build_rpr, remove, set_child,
    shading, sort_children, word_color,
};
use crate::styles::{read_fonts, read_styles};
use crate::template;

const WORD_TYPE: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml";

struct Writer<'a> {
    part: String,
    rels: Relationships,
    types: ContentTypes,
    changes: Changes,
    fonts: Fonts,
    media: &'a MediaStore,
    /// Media id to relationship id.
    images: HashMap<String, String>,
    /// List id used in the model to numbering id in the file.
    numbering: BTreeMap<String, String>,
    next_drawing: u32,
    warnings: BTreeSet<String>,
}

/// Writes `file` over `original`, or over a blank package when there is none.
pub fn write_docx(
    file: &WriterFile,
    original: Option<&Package>,
    media: &MediaStore,
) -> Result<(Vec<u8>, Vec<String>)> {
    let blank;
    let package = match original {
        Some(package) => package,
        None => {
            blank = template::package()?;
            &blank
        }
    };
    let part = package.main_part()?;
    let rels = package.relationships(&part)?;
    let theme = rels.of_kind("theme").map(|r| resolve(&part, &r.target));
    let mut writer = Writer {
        fonts: read_fonts(package, theme.as_deref()),
        types: package.content_types()?,
        changes: Changes::new(),
        images: HashMap::new(),
        numbering: BTreeMap::new(),
        next_drawing: 20_000,
        warnings: BTreeSet::new(),
        media,
        part,
        rels,
    };
    writer.numbering(file, package)?;
    writer.styles(file, package)?;

    let shell = Shell::read(&package.read_text(&writer.part)?)?;
    let mut out = String::from(DECLARATION);
    out.push_str("<w:document");
    for (name, value) in &shell.root_attrs {
        out.push_str(&format!(" {name}=\"{}\"", xml::escape(value)));
    }
    out.push('>');
    for element in &shell.before_body {
        element.write(&mut out);
    }
    out.push_str("<w:body>");
    writer.blocks(&file.doc.content, &mut out)?;
    let mut sect = shell.section.unwrap_or_else(|| Element::new("w:sectPr"));
    apply_page(&mut sect, &file.page);
    writer.header_footer(&mut sect, &file.header, "header")?;
    writer.header_footer(&mut sect, &file.footer, "footer")?;
    sort_children(&mut sect, SECT_ORDER);
    sect.write(&mut out);
    out.push_str("</w:body></w:document>");

    let part = writer.part.clone();
    writer.changes.insert(part.clone(), Some(out.into_bytes()));
    writer
        .changes
        .insert(rels_name(&part), Some(writer.rels.to_xml().into_bytes()));
    writer.changes.insert(
        "[Content_Types].xml".into(),
        Some(writer.types.to_xml().into_bytes()),
    );
    let bytes = package.save(writer.changes)?;
    Ok((bytes, writer.warnings.into_iter().collect()))
}

/// What surrounds the body in the original document part.
struct Shell {
    root_attrs: Vec<(String, String)>,
    before_body: Vec<Element>,
    section: Option<Element>,
}

impl Shell {
    fn read(text: &str) -> Result<Self> {
        let mut shell = Self {
            root_attrs: Vec::new(),
            before_body: Vec::new(),
            section: None,
        };
        let mut reader = XmlReader::new(text);
        let mut in_body = false;
        loop {
            match reader.next_token()? {
                Token::Open { element, empty } => match element.name.as_str() {
                    "w:document" => shell.root_attrs = element.attrs,
                    "w:body" => in_body = !empty,
                    "w:sectPr" if in_body => shell.section = Some(reader.finish(element, empty)?),
                    _ if in_body => reader.skip(empty)?,
                    _ => {
                        let element = reader.finish(element, empty)?;
                        shell.before_body.push(element);
                    }
                },
                Token::Close(name) if name == "w:body" => in_body = false,
                Token::End => break,
                _ => {}
            }
        }
        shell.root_attrs.retain(|(n, _)| n != "w:conformance");
        for (prefix, uri) in [
            (
                "w",
                "http://schemas.openxmlformats.org/wordprocessingml/2006/main",
            ),
            (
                "r",
                "http://schemas.openxmlformats.org/officeDocument/2006/relationships",
            ),
            (
                "wp",
                "http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing",
            ),
        ] {
            let name = format!("xmlns:{prefix}");
            if !shell.root_attrs.iter().any(|(n, _)| *n == name) {
                shell.root_attrs.push((name, uri.into()));
            }
        }
        Ok(shell)
    }
}

/// Parses raw XML carried by the model. Anything malformed is an error, never written out.
fn fragment(text: &str) -> Result<Vec<Element>> {
    let wrapped = xml::parse(&format!("<x>{text}</x>"))
        .map_err(|_| Error::invalid("The document holds damaged preserved content."))?;
    Ok(wrapped.elements().cloned().collect())
}

fn raw(node: &Node, attr: &str, name: &str) -> Result<Element> {
    match node.str(attr) {
        Some(text) => fragment(text)?
            .into_iter()
            .find(|e| e.name == name)
            .ok_or_else(|| Error::invalid("The document holds damaged preserved content.")),
        None => Ok(Element::new(name)),
    }
}

impl Writer<'_> {
    fn blocks(&mut self, blocks: &[Node], out: &mut String) -> Result<()> {
        for block in blocks {
            match block.kind.as_str() {
                "paragraph" => self.paragraph(block, out)?,
                "table" => self.table(block, out)?,
                "opaque_block" => {
                    for element in fragment(block.str("xml").unwrap_or_default())? {
                        element.write(out);
                    }
                }
                other => {
                    return Err(Error::invalid(format!(
                        "Unknown document block \"{other}\"."
                    )));
                }
            }
        }
        Ok(())
    }

    fn paragraph(&mut self, node: &Node, out: &mut String) -> Result<()> {
        out.push_str("<w:p>");
        let mut ppr = raw(node, "ppr", "w:pPr")?;
        let mut props = ParaProps::from_node(node);
        if node.flag("listFromStyle") {
            // Numbering belongs to the style; do not repeat it on the paragraph.
            props.list = ParaProps::read(&ppr).list;
        }
        props.apply(&mut ppr, &|id| {
            Some(
                self.numbering
                    .get(id)
                    .cloned()
                    .unwrap_or_else(|| id.to_owned()),
            )
        });
        if let Some(sect) = node.str("sect") {
            for element in fragment(sect)? {
                set_child(&mut ppr, element);
            }
        }
        if !ppr.children.is_empty() {
            sort_children(&mut ppr, PPR_ORDER);
            ppr.write(out);
        }
        self.inlines(&node.content, out)?;
        out.push_str("</w:p>");
        Ok(())
    }

    /// Writes runs, wrapping neighbours that share a link or a tracked insertion.
    fn inlines(&mut self, nodes: &[Node], out: &mut String) -> Result<()> {
        let mut at = 0;
        while at < nodes.len() {
            let wrapper = |n: &Node| (n.mark("link").cloned(), n.mark("inserted").cloned());
            let key = wrapper(&nodes[at]);
            let end = nodes[at..]
                .iter()
                .position(|n| wrapper(n) != key)
                .map_or(nodes.len(), |offset| at + offset);
            let (link, inserted) = key;
            let mut close = String::new();
            if let Some(link) = &link
                && let Some(open) = self.link(link)
            {
                out.push_str(&open);
                close.push_str("</w:hyperlink>");
            }
            if let Some(mark) = &inserted
                && let Some(element) = fragment(mark.str("xml").unwrap_or_default())?
                    .into_iter()
                    .find(|e| e.name == "w:ins")
            {
                let open = element.to_xml();
                out.push_str(open.strip_suffix("/>").unwrap_or("<w:ins"));
                out.push('>');
                close.insert_str(0, "</w:ins>");
            }
            for node in &nodes[at..end] {
                self.inline(node, out)?;
            }
            out.push_str(&close);
            at = end;
        }
        Ok(())
    }

    fn link(&mut self, mark: &Mark) -> Option<String> {
        let href = mark.str("href")?;
        let title = mark
            .str("title")
            .map(|t| format!(" w:tooltip=\"{}\"", xml::escape(t)))
            .unwrap_or_default();
        if let Some(anchor) = href.strip_prefix('#') {
            return Some(format!(
                "<w:hyperlink w:anchor=\"{}\"{title}>",
                xml::escape(anchor)
            ));
        }
        let id = self.rels.ensure("hyperlink", href, true);
        Some(format!("<w:hyperlink r:id=\"{id}\"{title}>"))
    }

    fn inline(&mut self, node: &Node, out: &mut String) -> Result<()> {
        if node.kind == "opaque" {
            for element in fragment(node.str("xml").unwrap_or_default())? {
                element.write(out);
            }
            return Ok(());
        }
        let mut body = String::new();
        match node.kind.as_str() {
            "text" => write_text(node.text.as_deref().unwrap_or_default(), &mut body),
            "hard_break" => body.push_str("<w:br/>"),
            "page_break" => body.push_str("<w:br w:type=\"page\"/>"),
            "image" => self.image(node, &mut body)?,
            other => {
                return Err(Error::invalid(format!(
                    "Unknown inline content \"{other}\"."
                )));
            }
        }
        if body.is_empty() {
            return Ok(());
        }
        out.push_str("<w:r>");
        if let Some(rpr) = build_rpr(&node.marks, &self.fonts) {
            rpr.write(out);
        }
        out.push_str(&body);
        out.push_str("</w:r>");
        Ok(())
    }

    fn image(&mut self, node: &Node, out: &mut String) -> Result<()> {
        let width = pt_to_emu(node.num("width").unwrap_or(72.0).clamp(1.0, 4000.0));
        let height = pt_to_emu(node.num("height").unwrap_or(72.0).clamp(1.0, 4000.0));
        if node.str("xml").is_some() {
            let mut drawing = raw(node, "xml", "w:drawing")?;
            let old = drawing
                .find("wp:extent")
                .map(|e| (e.attr_f64("cx"), e.attr_f64("cy")));
            // Sizes are rounded in the model; leave the original alone unless it was resized.
            let resized = old.is_none_or(|(w, h)| {
                (w.unwrap_or(0.0) - width as f64).abs() > 200.0
                    || (h.unwrap_or(0.0) - height as f64).abs() > 200.0
            });
            if resized {
                resize(&mut drawing, width, height);
            }
            drawing.write(out);
            return Ok(());
        }
        let id = node.str("media").unwrap_or_default();
        let Some(rel) = self.image_rel(id) else {
            self.warnings
                .insert("An image could not be found and was left out.".into());
            return Ok(());
        };
        self.next_drawing += 1;
        let number = self.next_drawing;
        let alt = xml::escape(node.str("alt").unwrap_or_default());
        out.push_str(&format!(
            "<w:drawing><wp:inline distT=\"0\" distB=\"0\" distL=\"0\" distR=\"0\"><wp:extent cx=\"{width}\" cy=\"{height}\"/>\
             <wp:docPr id=\"{number}\" name=\"Picture {number}\" descr=\"{alt}\"/>\
             <a:graphic xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\"><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/picture\">\
             <pic:pic xmlns:pic=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"><pic:nvPicPr><pic:cNvPr id=\"{number}\" name=\"Picture {number}\"/><pic:cNvPicPr/></pic:nvPicPr>\
             <pic:blipFill><a:blip r:embed=\"{rel}\"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill>\
             <pic:spPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"{width}\" cy=\"{height}\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></pic:spPr>\
             </pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing>"
        ));
        Ok(())
    }

    fn image_rel(&mut self, id: &str) -> Option<String> {
        if let Some(rel) = self.images.get(id) {
            return Some(rel.clone());
        }
        let media = self.media.get(id)?;
        let target = match &media.part {
            Some(part) => format!("/{part}"),
            None => {
                let name = format!("word/media/nex_{id}.{}", media.extension);
                self.types.ensure_default(media.extension, media.mime);
                self.changes
                    .insert(name.clone(), Some(media.bytes.to_vec()));
                format!("/{name}")
            }
        };
        let rel = self.rels.ensure("image", &target, false);
        self.images.insert(id.to_owned(), rel.clone());
        Some(rel)
    }

    fn table(&mut self, table: &Node, out: &mut String) -> Result<()> {
        // Lay cells out on the grid so that vertical merges can be written row by row.
        struct Placed<'n> {
            cell: &'n Node,
            span: usize,
            first: bool,
        }
        let mut grid: Vec<BTreeMap<usize, Placed<'_>>> = Vec::new();
        grid.resize_with(table.content.len(), BTreeMap::new);
        let mut occupied: BTreeSet<(usize, usize)> = BTreeSet::new();
        let mut widths: Vec<f64> = Vec::new();
        for (r, row) in table.content.iter().enumerate() {
            let mut column = 0;
            for cell in &row.content {
                while occupied.contains(&(r, column)) {
                    column += 1;
                }
                let span = cell.num("colspan").unwrap_or(1.0).clamp(1.0, 63.0) as usize;
                let rows = cell.num("rowspan").unwrap_or(1.0).max(1.0) as usize;
                let cell_widths = cell.attrs.get("colwidth").and_then(|v| v.as_array());
                if widths.len() < column + span {
                    widths.resize(column + span, 0.0);
                }
                for offset in 0..span {
                    if let Some(px) = cell_widths
                        .and_then(|w| w.get(offset))
                        .and_then(|v| v.as_f64())
                    {
                        widths[column + offset] = widths[column + offset].max(px);
                    }
                }
                for (down, line) in grid.iter_mut().enumerate().skip(r).take(rows) {
                    line.insert(
                        column,
                        Placed {
                            cell,
                            span,
                            first: down == r,
                        },
                    );
                    for offset in 0..span {
                        occupied.insert((down, column + offset));
                    }
                }
                column += span;
            }
        }
        // Columns with no set width share what is left of a typical text width.
        let known: f64 = widths.iter().sum();
        let unknown = widths.iter().filter(|w| **w <= 0.0).count();
        if unknown > 0 {
            let share = ((602.0 - known) / unknown as f64).max(48.0);
            for width in widths.iter_mut().filter(|w| **w <= 0.0) {
                *width = share;
            }
        }
        // The editor works in whole pixels. Reuse the exact original width of untouched columns.
        let original: Vec<f64> = table
            .attrs
            .get("grid")
            .and_then(|g| g.as_array())
            .filter(|g| g.len() == widths.len())
            .map(|g| g.iter().map(|v| v.as_f64().unwrap_or(0.0)).collect())
            .unwrap_or_default();
        let twips: Vec<i64> = widths
            .iter()
            .enumerate()
            .map(|(index, px)| match original.get(index) {
                Some(exact) if (exact / 15.0).round() == *px => exact.round() as i64,
                _ => (px * 15.0).round() as i64,
            })
            .collect();

        out.push_str("<w:tbl>");
        if table.str("tblpr").is_some() {
            raw(table, "tblpr", "w:tblPr")?.write(out);
        } else {
            out.push_str("<w:tblPr><w:tblW w:w=\"0\" w:type=\"auto\"/>");
            if table.attrs.get("borders").and_then(|v| v.as_bool()) != Some(false) {
                out.push_str("<w:tblBorders>");
                for side in ["top", "left", "bottom", "right", "insideH", "insideV"] {
                    out.push_str(&format!(
                        "<w:{side} w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"8A94A6\"/>"
                    ));
                }
                out.push_str("</w:tblBorders>");
            }
            out.push_str(
                "<w:tblCellMar><w:left w:w=\"108\" w:type=\"dxa\"/><w:right w:w=\"108\" w:type=\"dxa\"/></w:tblCellMar></w:tblPr>",
            );
        }
        out.push_str("<w:tblGrid>");
        for width in &twips {
            out.push_str(&format!("<w:gridCol w:w=\"{width}\"/>"));
        }
        out.push_str("</w:tblGrid>");
        for (row, cells) in table.content.iter().zip(&grid) {
            if cells.is_empty() {
                continue;
            }
            out.push_str("<w:tr>");
            if row.str("trpr").is_some() {
                let mut trpr = raw(row, "trpr", "w:trPr")?;
                remove(&mut trpr, "w:gridBefore");
                remove(&mut trpr, "w:gridAfter");
                trpr.write(out);
            }
            for (column, placed) in cells {
                out.push_str("<w:tc>");
                let mut tcpr = raw(placed.cell, "tcpr", "w:tcPr")?;
                let width: i64 = twips[*column..(*column + placed.span).min(twips.len())]
                    .iter()
                    .sum();
                set_child(
                    &mut tcpr,
                    Element::new("w:tcW")
                        .with("w:w", width)
                        .with("w:type", "dxa"),
                );
                remove(&mut tcpr, "w:gridSpan");
                remove(&mut tcpr, "w:vMerge");
                if placed.span > 1 {
                    set_child(
                        &mut tcpr,
                        Element::new("w:gridSpan").with("w:val", placed.span),
                    );
                }
                if placed.cell.num("rowspan").unwrap_or(1.0) > 1.0 {
                    let mut merge = Element::new("w:vMerge");
                    if placed.first {
                        merge.set_attr("w:val", "restart");
                    }
                    set_child(&mut tcpr, merge);
                }
                let fill = tcpr
                    .child("w:shd")
                    .and_then(|e| e.attr("w:fill"))
                    .and_then(crate::props::hex_color);
                if fill.as_deref() != placed.cell.str("background") {
                    remove(&mut tcpr, "w:shd");
                    if let Some(fill) = placed.cell.str("background").and_then(word_color) {
                        set_child(&mut tcpr, shading(&fill));
                    }
                }
                sort_children(&mut tcpr, TCPR_ORDER);
                tcpr.write(out);
                if placed.first {
                    self.blocks(&placed.cell.content, out)?;
                    // Word requires a cell to end with a paragraph.
                    if placed
                        .cell
                        .content
                        .last()
                        .is_none_or(|n| n.kind != "paragraph")
                    {
                        out.push_str("<w:p/>");
                    }
                } else {
                    out.push_str("<w:p/>");
                }
                out.push_str("</w:tc>");
            }
            out.push_str("</w:tr>");
        }
        out.push_str("</w:tbl>");
        Ok(())
    }

    fn header_footer(
        &mut self,
        sect: &mut Element,
        content: &HeaderFooter,
        kind: &str,
    ) -> Result<()> {
        if !content.changed {
            return Ok(());
        }
        let reference = format!("w:{kind}Reference");
        sect.children.retain(|n| {
            !matches!(n, XmlNode::Element(e) if e.name == reference
                && matches!(e.attr("w:type"), None | Some("default")))
        });
        let tag = if kind == "header" { "w:hdr" } else { "w:ftr" };
        let mut root = Element::new(tag).with(
            "xmlns:w",
            "http://schemas.openxmlformats.org/wordprocessingml/2006/main",
        );
        for paragraph in &content.paragraphs {
            let mut p = Element::new("w:p");
            let align = match paragraph.align.as_deref() {
                Some("justify") => Some("both"),
                Some(a @ ("center" | "right")) => Some(a),
                _ => None,
            };
            if let Some(align) = align {
                p = p.push(Element::new("w:pPr").push(Element::new("w:jc").with("w:val", align)));
            }
            let mut rest = paragraph.text.as_str();
            while !rest.is_empty() {
                let next = [("{page}", "PAGE"), ("{pages}", "NUMPAGES")]
                    .into_iter()
                    .filter_map(|(token, field)| Some((rest.find(token)?, token, field)))
                    .min();
                let (text, tail) = match next {
                    Some((at, token, _)) => (&rest[..at], &rest[at + token.len()..]),
                    None => (rest, ""),
                };
                if !text.is_empty() {
                    let mut runs = String::from("<w:r>");
                    write_text(text, &mut runs);
                    runs.push_str("</w:r>");
                    p.children
                        .extend(fragment(&runs)?.into_iter().map(XmlNode::Element));
                }
                if let Some((_, _, field)) = next {
                    p = p.push(
                        Element::new("w:fldSimple")
                            .with("w:instr", format!(" {field} "))
                            .push(Element::new("w:r").push(Element::new("w:t").text("1"))),
                    );
                }
                rest = tail;
            }
            root = root.push(p);
        }
        if content.paragraphs.is_empty() {
            root = root.push(Element::new("w:p"));
        }
        let name = format!("word/nex_{kind}.xml");
        self.changes.insert(
            name.clone(),
            Some(format!("{DECLARATION}{}", root.to_xml()).into_bytes()),
        );
        self.types
            .set_override(&name, &format!("{WORD_TYPE}.{kind}+xml"));
        let id = self.rels.ensure(kind, &format!("/{name}"), false);
        sect.children.insert(
            0,
            XmlNode::Element(
                Element::new(&reference)
                    .with("w:type", "default")
                    .with("r:id", id),
            ),
        );
        Ok(())
    }

    /// Adds definitions for lists created in the editor.
    fn numbering(&mut self, file: &WriterFile, package: &Package) -> Result<()> {
        let mut used = BTreeSet::new();
        file.doc.walk(&mut |n| {
            if n.kind == "paragraph"
                && let Some(id) = n.str("list")
            {
                used.insert(id.to_owned());
            }
        });
        let existing = self
            .rels
            .of_kind("numbering")
            .map(|r| resolve(&self.part, &r.target))
            .filter(|n| package.contains(n));
        let mut root = match &existing {
            Some(name) => package.read_xml(name)?,
            None => Element::new("w:numbering").with(
                "xmlns:w",
                "http://schemas.openxmlformats.org/wordprocessingml/2006/main",
            ),
        };
        let highest = |root: &Element, tag: &str, attr: &str| {
            root.elements()
                .filter(|e| e.name == tag)
                .filter_map(|e| e.attr_f64(attr))
                .fold(0.0, f64::max) as i64
        };
        let mut next_num = highest(&root, "w:num", "w:numId") + 1;
        let mut next_abstract = highest(&root, "w:abstractNum", "w:abstractNumId") + 1;
        let known: BTreeSet<String> = root
            .elements()
            .filter(|e| e.name == "w:num")
            .filter_map(|e| e.attr("w:numId").map(str::to_owned))
            .collect();
        let mut added = false;
        for id in used {
            if known.contains(&id) {
                continue;
            }
            let Some(levels) = file.lists.get(&id) else {
                continue;
            };
            let definition = abstract_num(next_abstract, levels);
            let at = root
                .children
                .iter()
                .position(|n| matches!(n, XmlNode::Element(e) if e.name == "w:num" || e.name == "w:numIdMacAtCleanup"))
                .unwrap_or(root.children.len());
            root.children.insert(at, XmlNode::Element(definition));
            let after = root
                .children
                .iter()
                .rposition(|n| matches!(n, XmlNode::Element(e) if e.name == "w:num" || e.name == "w:abstractNum"))
                .map_or(root.children.len(), |i| i + 1);
            root.children.insert(
                after,
                XmlNode::Element(
                    Element::new("w:num")
                        .with("w:numId", next_num)
                        .push(Element::new("w:abstractNumId").with("w:val", next_abstract)),
                ),
            );
            self.numbering.insert(id, next_num.to_string());
            next_num += 1;
            next_abstract += 1;
            added = true;
        }
        if added {
            let name = existing.unwrap_or_else(|| {
                self.rels
                    .ensure("numbering", "/word/nex_numbering.xml", false);
                self.types.set_override(
                    "word/nex_numbering.xml",
                    &format!("{WORD_TYPE}.numbering+xml"),
                );
                "word/nex_numbering.xml".into()
            });
            self.changes.insert(
                name,
                Some(format!("{DECLARATION}{}", root.to_xml()).into_bytes()),
            );
        }
        Ok(())
    }

    /// Copies our definition of any used style that the file does not define.
    fn styles(&mut self, file: &WriterFile, package: &Package) -> Result<()> {
        let mut used = BTreeSet::new();
        file.doc.walk(&mut |n| {
            if n.kind == "paragraph"
                && let Some(style) = n.str("style")
            {
                used.insert(style.to_owned());
            }
        });
        let existing = self
            .rels
            .of_kind("styles")
            .map(|r| resolve(&self.part, &r.target))
            .filter(|n| package.contains(n));
        let ours = template::package()?.read_xml("word/styles.xml")?;
        let mut root = match &existing {
            Some(name) => package.read_xml(name)?,
            None => {
                self.rels.ensure("styles", "/word/nex_styles.xml", false);
                self.types
                    .set_override("word/nex_styles.xml", &format!("{WORD_TYPE}.styles+xml"));
                ours.clone()
            }
        };
        let base = read_styles(&root, &self.fonts).default_id;
        let mut added = existing.is_none();
        for id in used {
            let has = |root: &Element| {
                root.elements()
                    .find(|e| e.name == "w:style" && e.attr("w:styleId") == Some(&id))
                    .cloned()
            };
            if has(&root).is_some() {
                continue;
            }
            if let Some(mut style) = has(&ours) {
                for link in ["w:basedOn", "w:next"] {
                    if let Some(e) = style.child_mut(link) {
                        e.set_attr("w:val", &base);
                    }
                }
                root.children.push(XmlNode::Element(style));
                added = true;
            }
        }
        if added {
            let name = existing.unwrap_or_else(|| "word/nex_styles.xml".into());
            self.changes.insert(
                name,
                Some(format!("{DECLARATION}{}", root.to_xml()).into_bytes()),
            );
        }
        Ok(())
    }
}

fn resize(element: &mut Element, width: i64, height: i64) {
    let is_size =
        element.name == "wp:extent" || element.name == "a:ext" && element.attr("cx").is_some();
    if is_size {
        element.set_attr("cx", width);
        element.set_attr("cy", height);
    }
    for child in &mut element.children {
        if let XmlNode::Element(e) = child {
            resize(e, width, height);
        }
    }
}

fn write_text(text: &str, out: &mut String) {
    let mut pending = String::new();
    let flush = |pending: &mut String, out: &mut String| {
        if !pending.is_empty() {
            out.push_str("<w:t xml:space=\"preserve\">");
            xml::escape_into(pending, out);
            out.push_str("</w:t>");
            pending.clear();
        }
    };
    for c in text.chars() {
        let element = match c {
            '\t' => "<w:tab/>",
            '\n' => "<w:br/>",
            '\u{2011}' => "<w:noBreakHyphen/>",
            '\u{ad}' => "<w:softHyphen/>",
            _ => {
                pending.push(c);
                continue;
            }
        };
        flush(&mut pending, out);
        out.push_str(element);
    }
    flush(&mut pending, out);
}

fn abstract_num(id: i64, levels: &[ListLevel]) -> Element {
    let mut root = Element::new("w:abstractNum")
        .with("w:abstractNumId", id)
        .push(Element::new("w:multiLevelType").with("w:val", "hybridMultilevel"));
    for (index, level) in levels.iter().take(9).enumerate() {
        let format = match level.format.as_str() {
            f @ ("bullet" | "lowerLetter" | "upperLetter" | "lowerRoman" | "upperRoman") => f,
            _ => "decimal",
        };
        let mut element = Element::new("w:lvl")
            .with("w:ilvl", index)
            .push(Element::new("w:start").with("w:val", level.start.max(0)))
            .push(Element::new("w:numFmt").with("w:val", format))
            .push(Element::new("w:lvlText").with("w:val", &level.text))
            .push(Element::new("w:lvlJc").with("w:val", "left"))
            .push(
                Element::new("w:pPr").push(
                    Element::new("w:ind")
                        .with("w:left", pt_to_twips(level.indent))
                        .with("w:hanging", pt_to_twips(level.hanging)),
                ),
            );
        if format == "bullet" {
            element = element.push(
                Element::new("w:rPr").push(
                    Element::new("w:rFonts")
                        .with("w:ascii", "Segoe UI Symbol")
                        .with("w:hAnsi", "Segoe UI Symbol")
                        .with("w:hint", "default"),
                ),
            );
        }
        root = root.push(element);
    }
    root
}
