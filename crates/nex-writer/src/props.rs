//! Reading and patching run, paragraph and section properties.
//!
//! The original property element travels with the model as raw XML. When writing, it is read
//! again and only settings that differ from the model are changed, so everything else in it
//! is preserved.

use std::collections::HashMap;

use nex_core::units::{mm_to_twips, pt_to_twips, twips_to_mm, twips_to_pt};
use nex_core::xml::{self, Element, Node as XmlNode};
use serde_json::Value;

use crate::model::{Mark, Node, PageSetup};

pub const PPR_ORDER: &[&str] = &[
    "pStyle",
    "keepNext",
    "keepLines",
    "pageBreakBefore",
    "framePr",
    "widowControl",
    "numPr",
    "suppressLineNumbers",
    "pBdr",
    "shd",
    "tabs",
    "suppressAutoHyphens",
    "kinsoku",
    "wordWrap",
    "overflowPunct",
    "topLinePunct",
    "autoSpaceDE",
    "autoSpaceDN",
    "bidi",
    "adjustRightInd",
    "snapToGrid",
    "spacing",
    "ind",
    "contextualSpacing",
    "mirrorIndents",
    "suppressOverlap",
    "jc",
    "textDirection",
    "textAlignment",
    "textboxTightWrap",
    "outlineLvl",
    "divId",
    "cnfStyle",
    "rPr",
    "sectPr",
    "pPrChange",
];

pub const RPR_ORDER: &[&str] = &[
    "ins",
    "del",
    "rStyle",
    "rFonts",
    "b",
    "bCs",
    "i",
    "iCs",
    "caps",
    "smallCaps",
    "strike",
    "dstrike",
    "outline",
    "shadow",
    "emboss",
    "imprint",
    "noProof",
    "snapToGrid",
    "vanish",
    "webHidden",
    "color",
    "spacing",
    "w",
    "kern",
    "position",
    "sz",
    "szCs",
    "highlight",
    "u",
    "effect",
    "bdr",
    "shd",
    "fitText",
    "vertAlign",
    "rtl",
    "cs",
    "em",
    "lang",
    "eastAsianLayout",
    "specVanish",
    "oMath",
    "rPrChange",
];

pub const TCPR_ORDER: &[&str] = &[
    "cnfStyle",
    "tcW",
    "gridSpan",
    "hMerge",
    "vMerge",
    "tcBorders",
    "shd",
    "noWrap",
    "tcMar",
    "textDirection",
    "tcFitText",
    "vAlign",
    "hideMark",
];

/// Sorts children into schema order. Extension elements go last.
pub fn sort_children(element: &mut Element, order: &[&str]) {
    let rank = |node: &XmlNode| match node {
        XmlNode::Element(e) => e
            .name
            .strip_prefix("w:")
            .and_then(|local| order.iter().position(|o| *o == local))
            .unwrap_or(order.len()),
        XmlNode::Text(_) => order.len(),
    };
    element.children.sort_by_key(rank);
}

pub fn remove(element: &mut Element, name: &str) {
    element
        .children
        .retain(|n| !matches!(n, XmlNode::Element(e) if e.name == name));
}

pub fn set_child(element: &mut Element, child: Element) {
    remove(element, &child.name);
    element.children.push(XmlNode::Element(child));
}

fn val(element: &Element) -> Option<&str> {
    element.attr("w:val")
}

pub fn on_off(element: &Element) -> bool {
    !matches!(val(element), Some("0" | "false" | "off" | "none"))
}

fn toggle(parent: &Element, name: &str) -> Option<bool> {
    parent.child(name).map(on_off)
}

/// Theme fonts by theme key, e.g. `minorHAnsi`.
#[derive(Debug, Default, Clone)]
pub struct Fonts {
    pub theme: HashMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct RunProps {
    pub bold: Option<bool>,
    pub italic: Option<bool>,
    pub underline: Option<String>,
    pub strike: Option<bool>,
    pub color: Option<String>,
    pub highlight: Option<String>,
    pub font: Option<String>,
    pub size: Option<f64>,
    pub vert: Option<String>,
}

const HIGHLIGHTS: &[(&str, &str)] = &[
    ("yellow", "#ffff00"),
    ("green", "#00ff00"),
    ("cyan", "#00ffff"),
    ("magenta", "#ff00ff"),
    ("blue", "#0000ff"),
    ("red", "#ff0000"),
    ("darkBlue", "#000080"),
    ("darkCyan", "#008080"),
    ("darkGreen", "#008000"),
    ("darkMagenta", "#800080"),
    ("darkRed", "#800000"),
    ("darkYellow", "#808000"),
    ("darkGray", "#808080"),
    ("lightGray", "#c0c0c0"),
    ("black", "#000000"),
    ("white", "#ffffff"),
];

/// `RRGGBB` to `#rrggbb`; `auto` and anything invalid is `None`.
pub fn hex_color(value: &str) -> Option<String> {
    (value.len() == 6 && value.bytes().all(|b| b.is_ascii_hexdigit()))
        .then(|| format!("#{}", value.to_ascii_lowercase()))
}

/// `#rrggbb` to `RRGGBB`, only if it is well formed.
pub fn word_color(value: &str) -> Option<String> {
    let hex = value.strip_prefix('#')?;
    (hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit())).then(|| hex.to_ascii_uppercase())
}

impl RunProps {
    pub fn read(rpr: &Element, fonts: &Fonts) -> Self {
        let font = rpr.child("w:rFonts").and_then(|f| {
            f.attr("w:asciiTheme")
                .and_then(|t| fonts.theme.get(t).cloned())
                .or_else(|| f.attr("w:ascii").map(str::to_owned))
                .or_else(|| f.attr("w:hAnsi").map(str::to_owned))
        });
        Self {
            bold: toggle(rpr, "w:b"),
            italic: toggle(rpr, "w:i"),
            underline: rpr.child("w:u").and_then(val).map(str::to_owned),
            strike: toggle(rpr, "w:strike"),
            color: rpr.child("w:color").and_then(val).and_then(hex_color),
            highlight: rpr
                .child("w:highlight")
                .and_then(val)
                .and_then(|v| HIGHLIGHTS.iter().find(|(n, _)| *n == v))
                .map(|(_, hex)| (*hex).to_owned())
                .or_else(|| {
                    rpr.child("w:shd")
                        .and_then(|s| s.attr("w:fill"))
                        .and_then(hex_color)
                }),
            font,
            size: rpr
                .child("w:sz")
                .and_then(|e| e.attr_f64("w:val"))
                .map(|half| half / 2.0)
                .filter(|s| (1.0..=1638.0).contains(s)),
            vert: rpr
                .child("w:vertAlign")
                .and_then(val)
                .filter(|v| *v != "baseline")
                .map(str::to_owned),
        }
    }

    pub fn from_marks(marks: &[Mark]) -> Self {
        let find = |kind: &str| marks.iter().find(|m| m.kind == kind);
        let on = |kind: &str| {
            find(kind).map(|m| m.attrs.get("on").and_then(Value::as_bool).unwrap_or(true))
        };
        let text = |kind: &str, attr: &str| find(kind).and_then(|m| m.str(attr)).map(str::to_owned);
        Self {
            bold: on("bold"),
            italic: on("italic"),
            underline: find("underline").map(|m| m.str("style").unwrap_or("single").to_owned()),
            strike: on("strike"),
            color: text("color", "color"),
            highlight: text("highlight", "color"),
            font: text("font", "family"),
            size: find("size")
                .and_then(|m| m.attrs.get("size"))
                .and_then(Value::as_f64),
            vert: text("vert", "align"),
        }
    }

    pub fn to_marks(&self) -> Vec<Mark> {
        let mut marks = Vec::new();
        for (kind, value) in [("bold", self.bold), ("italic", self.italic)] {
            if let Some(on) = value {
                marks.push(Mark::new(kind).with("on", on));
            }
        }
        if let Some(style) = &self.underline {
            marks.push(Mark::new("underline").with("style", style.as_str()));
        }
        if self.strike == Some(true) {
            marks.push(Mark::new("strike"));
        }
        for (kind, attr, value) in [
            ("color", "color", &self.color),
            ("highlight", "color", &self.highlight),
            ("font", "family", &self.font),
            ("vert", "align", &self.vert),
        ] {
            if let Some(value) = value {
                marks.push(Mark::new(kind).with(attr, value.as_str()));
            }
        }
        if let Some(size) = self.size {
            marks.push(Mark::new("size").with("size", size));
        }
        marks
    }

    /// Changes `rpr` so that it says what `self` says.
    pub fn apply(&self, rpr: &mut Element, fonts: &Fonts) {
        let old = Self::read(rpr, fonts);
        let flag = |rpr: &mut Element, name: &str, value: Option<bool>| match value {
            Some(true) => set_child(rpr, Element::new(name)),
            Some(false) => set_child(rpr, Element::new(name).with("w:val", 0)),
            None => remove(rpr, name),
        };
        if old.bold != self.bold {
            flag(rpr, "w:b", self.bold);
        }
        if old.italic != self.italic {
            flag(rpr, "w:i", self.italic);
        }
        if old.strike.unwrap_or(false) != self.strike.unwrap_or(false) {
            flag(rpr, "w:strike", self.strike);
        }
        let value = |rpr: &mut Element, name: &str, value: Option<String>| match value {
            Some(v) => set_child(rpr, Element::new(name).with("w:val", v)),
            None => remove(rpr, name),
        };
        if old.underline != self.underline {
            value(rpr, "w:u", self.underline.clone());
        }
        if old.color != self.color {
            value(rpr, "w:color", self.color.as_deref().and_then(word_color));
        }
        if old.vert != self.vert {
            value(rpr, "w:vertAlign", self.vert.clone());
        }
        if old.size != self.size {
            let half = self.size.map(|s| ((s * 2.0).round() as i64).to_string());
            value(rpr, "w:sz", half.clone());
            value(rpr, "w:szCs", half);
        }
        if old.highlight != self.highlight {
            remove(rpr, "w:highlight");
            remove(rpr, "w:shd");
            if let Some(color) = &self.highlight {
                match HIGHLIGHTS.iter().find(|(_, hex)| hex == color) {
                    Some((name, _)) => value(rpr, "w:highlight", Some((*name).into())),
                    None => {
                        if let Some(fill) = word_color(color) {
                            set_child(rpr, shading(&fill));
                        }
                    }
                }
            }
        }
        if old.font != self.font {
            remove(rpr, "w:rFonts");
            if let Some(font) = &self.font {
                set_child(
                    rpr,
                    Element::new("w:rFonts")
                        .with("w:ascii", font)
                        .with("w:hAnsi", font)
                        .with("w:eastAsia", font)
                        .with("w:cs", font),
                );
            }
        }
    }
}

pub fn shading(fill: &str) -> Element {
    Element::new("w:shd")
        .with("w:val", "clear")
        .with("w:color", "auto")
        .with("w:fill", fill)
}

/// Marks for a run. The raw properties are attached only if marks alone cannot express them.
pub fn run_marks(rpr: Option<&Element>, fonts: &Fonts) -> Vec<Mark> {
    let Some(rpr) = rpr else { return Vec::new() };
    let props = RunProps::read(rpr, fonts);
    let mut marks = props.to_marks();
    if build_rpr(&marks, fonts).as_ref() != Some(rpr) && !rpr.children.is_empty() {
        marks.push(Mark::new("rpr").with("xml", rpr.to_xml()));
    }
    marks
}

pub fn build_rpr(marks: &[Mark], fonts: &Fonts) -> Option<Element> {
    let mut rpr = marks
        .iter()
        .find(|m| m.kind == "rpr")
        .and_then(|m| m.str("xml"))
        .and_then(|x| xml::parse_fragment(x).ok())
        .filter(|e| e.name == "w:rPr")
        .unwrap_or_else(|| Element::new("w:rPr"));
    RunProps::from_marks(marks).apply(&mut rpr, fonts);
    sort_children(&mut rpr, RPR_ORDER);
    (!rpr.children.is_empty()).then_some(rpr)
}

/// Attributes to drop, then one to set.
type AttrChange = (&'static [&'static str], Option<(&'static str, i64)>);

#[derive(Debug, Clone, PartialEq, Default)]
pub struct ParaProps {
    pub style: Option<String>,
    pub align: Option<String>,
    pub indent: Option<f64>,
    pub indent_right: Option<f64>,
    pub first_line: Option<f64>,
    pub before: Option<f64>,
    pub after: Option<f64>,
    pub line: Option<f64>,
    pub break_before: bool,
    /// Numbering id and level. Id "0" switches off numbering that comes from the style.
    pub list: Option<(String, u8)>,
}

impl ParaProps {
    pub fn read(ppr: &Element) -> Self {
        let ind = ppr.child("w:ind");
        let spacing = ppr.child("w:spacing");
        let twips = |e: Option<&Element>, names: &[&str]| {
            names
                .iter()
                .find_map(|n| e.and_then(|e| e.attr_f64(n)))
                .map(twips_to_pt)
        };
        Self {
            style: ppr.child("w:pStyle").and_then(val).map(str::to_owned),
            align: ppr.child("w:jc").and_then(val).map(|v| {
                match v {
                    "center" => "center",
                    "right" | "end" => "right",
                    "both" | "distribute" => "justify",
                    _ => "left",
                }
                .to_owned()
            }),
            indent: twips(ind, &["w:left", "w:start"]),
            indent_right: twips(ind, &["w:right", "w:end"]),
            first_line: twips(ind, &["w:hanging"])
                .map(|v| -v)
                .or_else(|| twips(ind, &["w:firstLine"])),
            before: twips(spacing, &["w:before"]),
            after: twips(spacing, &["w:after"]),
            line: spacing
                .filter(|s| matches!(s.attr("w:lineRule"), None | Some("auto")))
                .and_then(|s| s.attr_f64("w:line"))
                .map(|v| nex_core::units::round2(v / 240.0)),
            break_before: toggle(ppr, "w:pageBreakBefore").unwrap_or(false),
            list: ppr.child("w:numPr").and_then(|n| {
                let id = n.child("w:numId").and_then(val)?.to_owned();
                let level = n
                    .child("w:ilvl")
                    .and_then(|e| e.attr_f64("w:val"))
                    .unwrap_or(0.0);
                Some((id, level.clamp(0.0, 8.0) as u8))
            }),
        }
    }

    pub fn from_node(node: &Node) -> Self {
        Self {
            style: node.str("style").map(str::to_owned),
            align: node.str("align").map(str::to_owned),
            indent: node.num("indent"),
            indent_right: node.num("indentRight"),
            first_line: node.num("firstLine"),
            before: node.num("before"),
            after: node.num("after"),
            line: node.num("line"),
            break_before: node.flag("breakBefore"),
            list: node.str("list").map(|id| {
                (
                    id.to_owned(),
                    node.num("level").unwrap_or(0.0).clamp(0.0, 8.0) as u8,
                )
            }),
        }
    }

    pub fn write_to_node(&self, node: &mut Node) {
        node.set("style", self.style.clone());
        node.set("align", self.align.clone());
        node.set("indent", self.indent);
        node.set("indentRight", self.indent_right);
        node.set("firstLine", self.first_line);
        node.set("before", self.before);
        node.set("after", self.after);
        node.set("line", self.line);
        if self.break_before {
            node.set("breakBefore", true);
        }
        if let Some((id, level)) = &self.list {
            node.set("list", id.as_str());
            node.set("level", *level);
        }
    }

    /// Changes `ppr` so that it says what `self` says. `num_id` maps list ids to numbering ids.
    pub fn apply(&self, ppr: &mut Element, num_id: &dyn Fn(&str) -> Option<String>) {
        let old = Self::read(ppr);
        if old.style != self.style {
            match &self.style {
                Some(style) => set_child(ppr, Element::new("w:pStyle").with("w:val", style)),
                None => remove(ppr, "w:pStyle"),
            }
        }
        if old.align != self.align {
            match self.align.as_deref() {
                Some(align) => {
                    let jc = match align {
                        "justify" => "both",
                        "center" | "right" => align,
                        _ => "left",
                    };
                    set_child(ppr, Element::new("w:jc").with("w:val", jc));
                }
                None => remove(ppr, "w:jc"),
            }
        }
        if old.break_before != self.break_before {
            if self.break_before {
                set_child(ppr, Element::new("w:pageBreakBefore"));
            } else {
                remove(ppr, "w:pageBreakBefore");
            }
        }
        let mut attrs = |name: &str, changes: Vec<AttrChange>| {
            let mut element = ppr
                .child(name)
                .cloned()
                .unwrap_or_else(|| Element::new(name));
            for (drop, set) in changes {
                element.attrs.retain(|(n, _)| !drop.contains(&n.as_str()));
                if let Some((attr, value)) = set {
                    element.set_attr(attr, value);
                }
            }
            remove(ppr, name);
            if !element.attrs.is_empty() {
                ppr.children.push(XmlNode::Element(element));
            }
        };
        let mut ind: Vec<AttrChange> = Vec::new();
        if old.indent != self.indent {
            ind.push((
                &["w:left", "w:start", "w:leftChars", "w:startChars"],
                self.indent.map(|v| ("w:left", pt_to_twips(v))),
            ));
        }
        if old.indent_right != self.indent_right {
            ind.push((
                &["w:right", "w:end", "w:rightChars", "w:endChars"],
                self.indent_right.map(|v| ("w:right", pt_to_twips(v))),
            ));
        }
        if old.first_line != self.first_line {
            ind.push((
                &[
                    "w:hanging",
                    "w:firstLine",
                    "w:hangingChars",
                    "w:firstLineChars",
                ],
                self.first_line.map(|v| {
                    if v < 0.0 {
                        ("w:hanging", pt_to_twips(-v))
                    } else {
                        ("w:firstLine", pt_to_twips(v))
                    }
                }),
            ));
        }
        if !ind.is_empty() {
            attrs("w:ind", ind);
        }
        let mut spacing: Vec<AttrChange> = Vec::new();
        if old.before != self.before {
            spacing.push((
                &["w:before", "w:beforeLines", "w:beforeAutospacing"],
                self.before.map(|v| ("w:before", pt_to_twips(v))),
            ));
        }
        if old.after != self.after {
            spacing.push((
                &["w:after", "w:afterLines", "w:afterAutospacing"],
                self.after.map(|v| ("w:after", pt_to_twips(v))),
            ));
        }
        if old.line != self.line {
            spacing.push((
                &["w:line", "w:lineRule"],
                self.line.map(|v| ("w:line", (v * 240.0).round() as i64)),
            ));
        }
        if !spacing.is_empty() {
            attrs("w:spacing", spacing);
        }
        if old.list != self.list {
            remove(ppr, "w:numPr");
            if let Some((id, level)) = &self.list
                && let Some(id) = num_id(id)
            {
                ppr.children.push(XmlNode::Element(
                    Element::new("w:numPr")
                        .push(Element::new("w:ilvl").with("w:val", level))
                        .push(Element::new("w:numId").with("w:val", id)),
                ));
            }
        }
    }
}

pub fn read_page(sect: &Element) -> PageSetup {
    let default = PageSetup::default();
    let size = sect.child("w:pgSz");
    let margin = sect.child("w:pgMar");
    let mm = |e: Option<&Element>, name: &str, fallback: f64| {
        e.and_then(|e| e.attr_f64(name))
            .map_or(fallback, |v| twips_to_mm(v.abs()))
    };
    let clamp = |v: f64| {
        if (10.0..=2000.0).contains(&v) {
            v
        } else {
            210.0
        }
    };
    let width = clamp(mm(size, "w:w", default.width));
    let height = clamp(mm(size, "w:h", default.height));
    PageSetup {
        width,
        height,
        top: mm(margin, "w:top", default.top).min(height / 2.0),
        right: mm(margin, "w:right", default.right).min(width / 2.0),
        bottom: mm(margin, "w:bottom", default.bottom).min(height / 2.0),
        left: mm(margin, "w:left", default.left).min(width / 2.0),
    }
}

pub fn apply_page(sect: &mut Element, page: &PageSetup) {
    let old = read_page(sect);
    let has_size = sect.child("w:pgSz").is_some();
    if !has_size || (old.width, old.height) != (page.width, page.height) {
        let mut size = Element::new("w:pgSz")
            .with("w:w", mm_to_twips(page.width))
            .with("w:h", mm_to_twips(page.height));
        if page.width > page.height {
            size.set_attr("w:orient", "landscape");
        }
        set_child(sect, size);
    }
    let mut margin = sect.child("w:pgMar").cloned().unwrap_or_else(|| {
        Element::new("w:pgMar")
            .with("w:header", 708)
            .with("w:footer", 708)
            .with("w:gutter", 0)
    });
    for (name, before, now) in [
        ("w:top", old.top, page.top),
        ("w:right", old.right, page.right),
        ("w:bottom", old.bottom, page.bottom),
        ("w:left", old.left, page.left),
    ] {
        if margin.attr(name).is_none() || before != now {
            margin.set_attr(name, mm_to_twips(now));
        }
    }
    set_child(sect, margin);
    sort_children(sect, SECT_ORDER);
}

pub const SECT_ORDER: &[&str] = &[
    "headerReference",
    "footerReference",
    "footnotePr",
    "endnotePr",
    "type",
    "pgSz",
    "pgMar",
    "paperSrc",
    "pgBorders",
    "lnNumType",
    "pgNumType",
    "cols",
    "formProt",
    "vAlign",
    "noEndnote",
    "titlePg",
    "textDirection",
    "bidi",
    "rtlGutter",
    "docGrid",
    "printerSettings",
    "sectPrChange",
];
