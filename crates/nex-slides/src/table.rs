//! Draws tables as cells with text. They are shown, not edited.

use std::collections::HashMap;

use nex_core::Package;
use nex_core::opc::{Relationships, resolve};
use nex_core::units::emu_to_pt;
use nex_core::xml::Element;

use crate::draw::{self, Colors};
use crate::model::{Anchor, Fill, Line, Object, TextBody, TextStyle};
use crate::text;

/// The style new tables get in Office. Files often use it without including it.
const MEDIUM_2: &str = "{5C22544A-7EE6-4342-B048-85BDC9FD1C3A}";

#[derive(Default)]
pub struct Styles(HashMap<String, Element>);

impl Styles {
    pub fn read(package: &Package, main: &str, rels: &Relationships) -> Self {
        // A damaged style list only costs the look of tables.
        let root = rels
            .of_kind("tableStyles")
            .and_then(|r| package.read_xml(&resolve(main, &r.target)).ok());
        Self(
            root.iter()
                .flat_map(Element::elements)
                .filter_map(|s| Some((s.attr("styleId")?.to_owned(), s.clone())))
                .collect(),
        )
    }
}

#[derive(Clone, Default)]
struct Look {
    fill: Option<Fill>,
    color: Option<String>,
    bold: bool,
    line: Option<Line>,
}

impl Look {
    fn read(style: Option<&Element>, part: &str, colors: &Colors, built_in: bool) -> Self {
        if built_in {
            let solid = |c: &str| Some(Fill::Solid { color: c.into() });
            let line = Some(Line {
                color: "lt1".into(),
                width: 1.0,
                dash: "solid".into(),
                head: false,
                tail: false,
            });
            return match part {
                "a:wholeTbl" => Self {
                    fill: solid("accent1;tint=20000"),
                    color: Some("dk1".into()),
                    bold: false,
                    line,
                },
                "a:band1H" => Self {
                    fill: solid("accent1;tint=40000"),
                    ..Self::default()
                },
                "a:firstRow" | "a:firstCol" | "a:lastRow" | "a:lastCol" => Self {
                    fill: solid("accent1"),
                    color: Some("lt1".into()),
                    bold: true,
                    line: None,
                },
                _ => Self::default(),
            };
        }
        let Some(e) = style.and_then(|s| s.child(part)) else {
            return Self::default();
        };
        let cell = e.child("a:tcStyle");
        let text = e.child("a:tcTxStyle");
        Self {
            fill: cell
                .and_then(|c| c.child("a:fill"))
                .and_then(|f| draw::fill(f, colors, &mut |_| None)),
            color: text.and_then(|t| draw::color(t, colors)),
            bold: text.is_some_and(|t| t.attr("b") == Some("on")),
            line: cell
                .and_then(|c| c.child("a:tcBdr"))
                .and_then(|b| b.child("a:insideH").or_else(|| b.child("a:bottom")))
                .and_then(|b| b.child("a:ln"))
                .and_then(|l| draw::line(l, None, colors))
                .flatten(),
        }
    }

    fn over(self, base: &Self) -> Self {
        Self {
            fill: self.fill.or_else(|| base.fill.clone()),
            color: self.color.or_else(|| base.color.clone()),
            bold: self.bold || base.bold,
            line: self.line.or_else(|| base.line.clone()),
        }
    }
}

/// Returns the cells and the size of the table.
pub fn draw(
    table: &Element,
    styles: &Styles,
    colors: &Colors,
    rels: &Relationships,
    base: &TextStyle,
    style_index: &mut dyn FnMut(TextStyle) -> usize,
) -> (Vec<Object>, [f64; 2]) {
    let props = table.child("a:tblPr");
    let id = props
        .and_then(|p| p.child("a:tableStyleId"))
        .map(Element::text_content);
    let style = id.as_ref().and_then(|id| styles.0.get(id));
    let built_in = style.is_none() && id.as_deref() == Some(MEDIUM_2);
    let on = |name: &str| props.is_some_and(|p| matches!(p.attr(name), Some("1" | "true")));
    let look = |part: &str| Look::read(style, part, colors, built_in);
    let whole = look("a:wholeTbl");
    let (first_row, last_row) = (look("a:firstRow"), look("a:lastRow"));
    let (first_col, last_col) = (look("a:firstCol"), look("a:lastCol"));
    let (band, band_2) = (look("a:band1H"), look("a:band2H"));

    let widths: Vec<f64> = table
        .child("a:tblGrid")
        .into_iter()
        .flat_map(Element::elements)
        .map(|c| emu_to_pt(c.attr_f64("w").unwrap_or(0.0).max(0.0)))
        .collect();
    let rows: Vec<&Element> = table.elements().filter(|e| e.name == "a:tr").collect();
    let heights: Vec<f64> = rows
        .iter()
        .map(|r| emu_to_pt(r.attr_f64("h").unwrap_or(0.0).max(0.0)))
        .collect();
    let mut out = Vec::new();
    let mut y = 0.0;
    for (r, row) in rows.iter().enumerate() {
        let mut x = 0.0;
        for (c, cell) in row.elements().filter(|e| e.name == "a:tc").enumerate() {
            let width = widths.get(c).copied().unwrap_or(0.0);
            let merged = |name: &str| matches!(cell.attr(name), Some("1" | "true"));
            if merged("hMerge") || merged("vMerge") {
                x += width;
                continue;
            }
            let span = |name: &str| cell.attr_f64(name).map_or(1, |v| v.max(1.0) as usize);
            let (across, down) = (span("gridSpan"), span("rowSpan"));
            let mut shown = whole.clone();
            if on("bandRow") {
                let index = r - usize::from(on("firstRow") && r > 0);
                shown = if index.is_multiple_of(2) {
                    &band
                } else {
                    &band_2
                }
                .clone()
                .over(&shown);
            }
            for (is, part) in [
                (on("lastCol") && c + across >= widths.len(), &last_col),
                (on("firstCol") && c == 0, &first_col),
                (on("lastRow") && r + down >= rows.len(), &last_row),
                (on("firstRow") && r == 0, &first_row),
            ] {
                if is {
                    shown = part.clone().over(&shown);
                }
            }
            let own = cell.child("a:tcPr");
            let mut body = TextBody::default();
            if let Some(own) = own {
                for (i, name) in ["marL", "marT", "marR", "marB"].iter().enumerate() {
                    if let Some(v) = own.attr_f64(name) {
                        body.insets[i] = emu_to_pt(v);
                    }
                }
                body.anchor = match own.attr("anchor") {
                    Some("ctr") => Anchor::Middle,
                    Some("b") => Anchor::Bottom,
                    _ => Anchor::Top,
                };
            }
            let mut levels = TextStyle::default();
            if let Some(text) = cell.child("a:txBody") {
                body.paragraphs = text::paragraphs(text, colors, rels);
            }
            text::overlay(&mut levels, base);
            for level in &mut levels.0 {
                if let Some(color) = &shown.color {
                    level.run.color = Some(color.clone());
                }
                if shown.bold {
                    level.run.bold = Some(true);
                }
            }
            let line = own
                .and_then(|o| {
                    ["a:lnB", "a:lnT", "a:lnR", "a:lnL"]
                        .iter()
                        .find_map(|n| o.child(n))
                })
                .and_then(|l| draw::line(l, shown.line.as_ref(), colors));
            out.push(Object {
                x,
                y,
                w: widths.iter().skip(c).take(across).sum(),
                h: heights.iter().skip(r).take(down).sum(),
                shape: "rect".into(),
                fill: own
                    .and_then(|o| draw::fill(o, colors, &mut |_| None))
                    .or(shown.fill)
                    .filter(|f| *f != Fill::None),
                line: line.unwrap_or(shown.line),
                text: Some(body),
                style: style_index(levels),
                ..Object::default()
            });
            x += width;
        }
        y += heights[r];
    }
    (out, [widths.iter().sum(), y])
}
