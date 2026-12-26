//! Cell formats: `styles.xml` and theme colors.

use std::collections::HashMap;

use nex_core::xml::{Element, Node};

use crate::numfmt;
use crate::style::{Border, Color, HAlign, LineStyle, Style, VAlign};

/// The old fixed palette, from index 8 on.
const PALETTE: [u32; 56] = [
    0x000000, 0xFFFFFF, 0xFF0000, 0x00FF00, 0x0000FF, 0xFFFF00, 0xFF00FF, 0x00FFFF, 0x800000,
    0x008000, 0x000080, 0x808000, 0x800080, 0x008080, 0xC0C0C0, 0x808080, 0x9999FF, 0x993366,
    0xFFFFCC, 0xCCFFFF, 0x660066, 0xFF8080, 0x0066CC, 0xCCCCFF, 0x000080, 0xFF00FF, 0xFFFF00,
    0x00FFFF, 0x800080, 0x800000, 0x008080, 0x0000FF, 0x00CCFF, 0xCCFFFF, 0xCCFFCC, 0xFFFF99,
    0x99CCFF, 0xFF99CC, 0xCC99FF, 0xFFCC99, 0x3366FF, 0x33CCCC, 0x99CC00, 0xFFCC00, 0xFF9900,
    0xFF6600, 0x666699, 0x969696, 0x003366, 0x339966, 0x003300, 0x333300, 0x993300, 0x993366,
    0x333399, 0x333333,
];

/// Theme colors in the order cells refer to them.
#[derive(Debug, Clone)]
pub struct Theme(pub [Color; 12]);

impl Default for Theme {
    fn default() -> Self {
        Self(
            [
                0xFFFFFF, 0x000000, 0xE7E6E6, 0x44546A, 0x4472C4, 0xED7D31, 0xA5A5A5, 0xFFC000,
                0x5B9BD5, 0x70AD47, 0x0563C1, 0x954F72,
            ]
            .map(Color),
        )
    }
}

impl Theme {
    pub fn read(root: &Element) -> Self {
        let mut theme = Self::default();
        let Some(scheme) = root.find("a:clrScheme") else {
            return theme;
        };
        const NAMES: [&str; 12] = [
            "a:lt1",
            "a:dk1",
            "a:lt2",
            "a:dk2",
            "a:accent1",
            "a:accent2",
            "a:accent3",
            "a:accent4",
            "a:accent5",
            "a:accent6",
            "a:hlink",
            "a:folHlink",
        ];
        for (slot, name) in theme.0.iter_mut().zip(NAMES) {
            let found = scheme
                .child(name)
                .and_then(|e| e.elements().next())
                .and_then(|e| e.attr("lastClr").or_else(|| e.attr("val")))
                .and_then(Color::parse);
            if let Some(color) = found {
                *slot = color;
            }
        }
        theme
    }

    /// Resolves names such as `accent1` or `tx1`.
    pub fn named(&self, name: &str) -> Option<Color> {
        let at = match name {
            "bg1" | "lt1" => 0,
            "tx1" | "dk1" => 1,
            "bg2" | "lt2" => 2,
            "tx2" | "dk2" => 3,
            "hlink" => 10,
            "folHlink" => 11,
            _ => {
                3 + name
                    .strip_prefix("accent")?
                    .parse::<usize>()
                    .ok()
                    .filter(|n| (1..=6).contains(n))?
            }
        };
        Some(self.0[at])
    }

    fn color(&self, e: &Element) -> Option<Color> {
        let base = if let Some(rgb) = e.attr("rgb") {
            Color::parse(rgb)?
        } else if let Some(theme) = e.attr("theme").and_then(|t| t.parse::<usize>().ok()) {
            *self.0.get(theme)?
        } else {
            let index = e.attr("indexed")?.parse::<usize>().ok()?;
            // 64 and 65 are the system's text and background colors.
            Color(*PALETTE.get(if index < 8 { index } else { index - 8 })?)
        };
        Some(base.tint(e.attr_f64("tint").unwrap_or(0.0)))
    }
}

fn is_on(font: &Element, name: &str) -> bool {
    font.child(name)
        .is_some_and(|e| !matches!(e.attr("val"), Some("0" | "false" | "none")))
}

fn fill_color(fill: &Element, theme: &Theme) -> Option<Color> {
    if let Some(gradient) = fill.child("gradientFill") {
        return gradient.find("color").and_then(|c| theme.color(c));
    }
    let pattern = fill.child("patternFill")?;
    let color = |name: &str| pattern.child(name).and_then(|c| theme.color(c));
    let share = match pattern.attr("patternType").unwrap_or("none") {
        "none" => return None,
        "solid" => return color("fgColor"),
        // Other patterns are shown as the mix of their two colors.
        "gray0625" => 0.0625,
        "gray125" => 0.125,
        "darkGray" => 0.75,
        "mediumGray" | "darkDown" | "darkUp" | "darkHorizontal" | "darkVertical" | "darkGrid"
        | "darkTrellis" => 0.5,
        _ => 0.25,
    };
    let (front, back) = (
        color("fgColor").unwrap_or(Color(0)),
        color("bgColor").unwrap_or(Color(0xFF_FFFF)),
    );
    let mix = |shift: u32| {
        let part = |c: Color| f64::from(c.0 >> shift & 255);
        ((part(front) * share + part(back) * (1.0 - share)).round() as u32) << shift
    };
    Some(Color(mix(16) | mix(8) | mix(0)))
}

const SIDES: [&str; 4] = ["top", "right", "bottom", "left"];

fn border(e: &Element, theme: &Theme) -> Option<Border> {
    let style = match e.attr("style")? {
        "none" => return None,
        "mediumDashed" | "dashDot" | "mediumDashDot" | "dashDotDot" | "mediumDashDotDot"
        | "slantDashDot" => LineStyle::Dashed,
        other => LineStyle::parse(other).unwrap_or(LineStyle::Thin),
    };
    let color = e
        .child("color")
        .and_then(|c| theme.color(c))
        .unwrap_or(Color(0));
    Some(Border { style, color })
}

pub fn read(root: &Element, theme: &Theme) -> Vec<Style> {
    let list = |name: &str| {
        root.child(name)
            .map(|e| e.elements().collect::<Vec<_>>())
            .unwrap_or_default()
    };
    let formats: HashMap<u32, &str> = list("numFmts")
        .into_iter()
        .filter_map(|e| Some((e.attr("numFmtId")?.parse().ok()?, e.attr("formatCode")?)))
        .collect();
    let (fonts, fills, borders) = (list("fonts"), list("fills"), list("borders"));
    let index = |xf: &Element, name: &str| {
        xf.attr(name)
            .and_then(|v| v.parse::<usize>().ok())
            .unwrap_or(0)
    };
    let mut out: Vec<Style> = list("cellXfs")
        .into_iter()
        .enumerate()
        .map(|(i, xf)| {
            let mut style = Style {
                base: Some(i as u32),
                ..Style::default()
            };
            if let Some(font) = fonts.get(index(xf, "fontId")) {
                if let Some(name) = font.child("name").and_then(|e| e.attr("val")) {
                    style.font = name.into();
                }
                if let Some(size) = font.child("sz").and_then(|e| e.attr_f64("val")) {
                    style.size = size;
                }
                style.bold = is_on(font, "b");
                style.italic = is_on(font, "i");
                style.underline = is_on(font, "u");
                style.strike = is_on(font, "strike");
                style.color = font
                    .child("color")
                    // The theme's plain text color is the same as "automatic".
                    .filter(|c| c.attr("theme") != Some("1") || c.attr("tint").is_some())
                    .and_then(|c| theme.color(c));
            }
            style.fill = fills
                .get(index(xf, "fillId"))
                .and_then(|f| fill_color(f, theme));
            if let Some(b) = borders.get(index(xf, "borderId")) {
                style.borders = SIDES.map(|side| b.child(side).and_then(|e| border(e, theme)));
            }
            let format = index(xf, "numFmtId") as u32;
            if let Some(code) = formats
                .get(&format)
                .copied()
                .or_else(|| numfmt::builtin(format))
            {
                style.format = code.into();
            }
            if let Some(a) = xf.child("alignment") {
                style.align = match a.attr("horizontal") {
                    Some("centerContinuous") => Some(HAlign::Center),
                    Some("distributed") => Some(HAlign::Justify),
                    Some(other) => HAlign::parse(other),
                    None => None,
                };
                style.valign = match a.attr("vertical") {
                    Some("top") => VAlign::Top,
                    Some("bottom") | None => VAlign::Bottom,
                    Some(_) => VAlign::Center,
                };
                style.wrap = matches!(a.attr("wrapText"), Some("1" | "true"));
                style.indent = a
                    .attr("indent")
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(0)
                    .min(15);
            }
            style
        })
        .collect();
    if out.is_empty() {
        out.push(Style::default());
    }
    out
}

/// Adds the styles the user created. Returns the file index of every style.
pub fn write(root: &mut Element, styles: &[Style], from_file: usize, used: &[bool]) -> Vec<u32> {
    let mut indexes: Vec<u32> = (0..styles.len() as u32).collect();
    for (i, style) in styles.iter().enumerate().skip(from_file) {
        if !used.get(i).copied().unwrap_or(false) {
            indexes[i] = 0;
            continue;
        }
        let base = style.base.map_or(0, |b| b as usize);
        let old = styles
            .get(base)
            .filter(|_| base < from_file)
            .unwrap_or(&styles[0]);
        let mut xf = nth(root, "cellXfs", base).unwrap_or_else(|| {
            Element::new("xf")
                .with("numFmtId", 0)
                .with("fontId", 0)
                .with("fillId", 0)
                .with("borderId", 0)
                .with("xfId", 0)
        });
        let id = |xf: &Element, name: &str| {
            xf.attr(name)
                .and_then(|v| v.parse::<usize>().ok())
                .unwrap_or(0)
        };
        if font_part(style) != font_part(old) {
            let font =
                nth(root, "fonts", id(&xf, "fontId")).unwrap_or_else(|| Element::new("font"));
            xf.set_attr("fontId", add(root, "fonts", change_font(font, style, old)));
            xf.set_attr("applyFont", 1);
        }
        if style.fill != old.fill {
            let fill = match style.fill {
                None => Element::new("patternFill").with("patternType", "none"),
                Some(color) => Element::new("patternFill")
                    .with("patternType", "solid")
                    .push(Element::new("fgColor").with("rgb", color.argb()))
                    .push(Element::new("bgColor").with("indexed", 64)),
            };
            xf.set_attr(
                "fillId",
                add(root, "fills", Element::new("fill").push(fill)),
            );
            xf.set_attr("applyFill", 1);
        }
        if style.borders != old.borders {
            let previous = nth(root, "borders", id(&xf, "borderId"));
            xf.set_attr(
                "borderId",
                add(root, "borders", change_border(previous, style, old)),
            );
            xf.set_attr("applyBorder", 1);
        }
        if style.format != old.format {
            xf.set_attr("numFmtId", number_format(root, &style.format));
            xf.set_attr("applyNumberFormat", 1);
        }
        let layout = |s: &Style| (s.align, s.valign, s.wrap, s.indent);
        if layout(style) != layout(old) {
            let mut a = xf
                .child("alignment")
                .cloned()
                .unwrap_or_else(|| Element::new("alignment"));
            a.attrs.retain(|(n, _)| {
                !matches!(
                    n.as_str(),
                    "horizontal" | "vertical" | "wrapText" | "indent"
                )
            });
            if let Some(align) = style.align {
                a.set_attr("horizontal", align.as_str());
            }
            if style.valign != VAlign::Bottom {
                a.set_attr("vertical", style.valign.as_str());
            }
            if style.wrap {
                a.set_attr("wrapText", 1);
            }
            if style.indent > 0 {
                a.set_attr("indent", style.indent);
            }
            xf.children
                .retain(|n| !matches!(n, Node::Element(e) if e.name == "alignment"));
            if !a.attrs.is_empty() {
                xf.children.insert(0, Node::Element(a));
            }
            xf.set_attr("applyAlignment", 1);
        }
        indexes[i] = add(root, "cellXfs", xf);
    }
    indexes
}

fn font_part(s: &Style) -> (&str, f64, bool, bool, bool, bool, Option<Color>) {
    (
        &s.font,
        s.size,
        s.bold,
        s.italic,
        s.underline,
        s.strike,
        s.color,
    )
}

const FONT_ORDER: [&str; 15] = [
    "b",
    "i",
    "strike",
    "condense",
    "extend",
    "outline",
    "shadow",
    "u",
    "vertAlign",
    "sz",
    "color",
    "name",
    "family",
    "charset",
    "scheme",
];

fn change_font(font: Element, style: &Style, old: &Style) -> Element {
    let mut parts: Vec<Element> = font.elements().cloned().collect();
    let mut set = |name: &str, element: Option<Element>| {
        parts.retain(|e| e.name != name);
        parts.extend(element);
    };
    for (name, on, was) in [
        ("b", style.bold, old.bold),
        ("i", style.italic, old.italic),
        ("strike", style.strike, old.strike),
        ("u", style.underline, old.underline),
    ] {
        if on != was {
            set(name, on.then(|| Element::new(name)));
        }
    }
    if style.size != old.size {
        set("sz", Some(Element::new("sz").with("val", style.size)));
    }
    if style.color != old.color {
        let color = Element::new("color");
        set(
            "color",
            Some(match style.color {
                Some(c) => color.with("rgb", c.argb()),
                None => color.with("theme", 1),
            }),
        );
    }
    if style.font != old.font {
        set("name", Some(Element::new("name").with("val", &style.font)));
        // These describe the previous font.
        for name in ["scheme", "family", "charset"] {
            set(name, None);
        }
    }
    parts.sort_by_key(|e| {
        FONT_ORDER
            .iter()
            .position(|n| *n == e.name)
            .unwrap_or(FONT_ORDER.len())
    });
    Element {
        children: parts.into_iter().map(Node::Element).collect(),
        ..font
    }
}

fn change_border(previous: Option<Element>, style: &Style, old: &Style) -> Element {
    let previous = previous.unwrap_or_else(|| Element::new("border"));
    let mut out = Element {
        children: Vec::new(),
        ..previous.clone()
    };
    for side in ["left", "right", "top", "bottom"] {
        let i = SIDES.iter().position(|s| *s == side).unwrap_or(0);
        let element = if style.borders[i] == old.borders[i] {
            previous
                .child(side)
                .cloned()
                .unwrap_or_else(|| Element::new(side))
        } else if let Some(b) = style.borders[i] {
            Element::new(side)
                .with("style", b.style.as_str())
                .push(Element::new("color").with("rgb", b.color.argb()))
        } else {
            Element::new(side)
        };
        out = out.push(element);
    }
    for other in previous
        .elements()
        .filter(|e| !SIDES.contains(&e.name.as_str()))
    {
        out = out.push(other.clone());
    }
    if out.child("diagonal").is_none() {
        out = out.push(Element::new("diagonal"));
    }
    out
}

fn number_format(root: &mut Element, code: &str) -> u32 {
    // Only formats that every program shows the same way are written as numbers.
    let same_everywhere = (0..=4).chain(9..=13).chain(15..=21).chain(45..=49);
    if let Some(id) = same_everywhere
        .into_iter()
        .find(|id| numfmt::builtin(*id) == Some(code))
    {
        return id;
    }
    let mut next = 164;
    for e in root.child("numFmts").iter().flat_map(|e| e.elements()) {
        let id = e.attr("numFmtId").and_then(|v| v.parse().ok()).unwrap_or(0);
        if e.attr("formatCode") == Some(code) {
            return id;
        }
        next = next.max(id + 1);
    }
    if root.child("numFmts").is_none() {
        root.children
            .insert(0, Node::Element(Element::new("numFmts")));
    }
    add(
        root,
        "numFmts",
        Element::new("numFmt")
            .with("numFmtId", next)
            .with("formatCode", code),
    );
    next
}

fn nth(root: &Element, list: &str, index: usize) -> Option<Element> {
    root.child(list)?.elements().nth(index).cloned()
}

/// Appends to a list unless the same entry is there already.
fn add(root: &mut Element, list: &str, element: Element) -> u32 {
    if root.child(list).is_none() {
        root.children.push(Node::Element(Element::new(list)));
    }
    let Some(list) = root.child_mut(list) else {
        return 0;
    };
    if let Some(at) = list.elements().position(|e| *e == element) {
        return at as u32;
    }
    list.children.push(Node::Element(element));
    let count = list.elements().count();
    list.set_attr("count", count);
    count as u32 - 1
}
