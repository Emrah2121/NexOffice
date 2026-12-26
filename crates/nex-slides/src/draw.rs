//! DrawingML pieces shared by reading and writing: colours, fills, lines, geometry.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use nex_core::units::{emu_to_pt, pt_to_emu};
use nex_core::xml::{Element, number};

use crate::model::{Fill, Line, Path};

/// What names in colours mean at a place in the file.
#[derive(Debug, Clone, Default)]
pub struct Colors {
    /// `bg1` to `lt1` and so on.
    pub map: BTreeMap<String, String>,
    /// Stands in for `phClr` in theme formats.
    pub base: Option<String>,
}

/// The colour in an element such as `<a:solidFill>`.
pub fn color(holder: &Element, colors: &Colors) -> Option<String> {
    holder.elements().find_map(|e| one_color(e, colors))
}

fn one_color(e: &Element, colors: &Colors) -> Option<String> {
    let val = e.attr("val");
    let share = |name: &str| {
        let raw = e.attr(name).unwrap_or("0");
        number(raw.trim_end_matches('%')).unwrap_or(0.0)
            / if raw.ends_with('%') { 100.0 } else { 100_000.0 }
    };
    let mut out = match e.name.as_str() {
        "a:srgbClr" => hex(val?)?,
        "a:sysClr" => hex(e.attr("lastClr").unwrap_or(if val == Some("window") {
            "FFFFFF"
        } else {
            "000000"
        }))?,
        "a:schemeClr" => match val? {
            "phClr" => colors.base.clone().unwrap_or_else(|| "dk1".into()),
            name => colors.map.get(name).cloned().unwrap_or_else(|| {
                match name {
                    "bg1" => "lt1",
                    "bg2" => "lt2",
                    "tx1" => "dk1",
                    "tx2" => "dk2",
                    other => other,
                }
                .to_owned()
            }),
        },
        "a:prstClr" => preset_color(val?).to_owned(),
        "a:scrgbClr" => {
            let part = |name| {
                let v: f64 = share(name).clamp(0.0, 1.0);
                let v = if v <= 0.003_130_8 {
                    v * 12.92
                } else {
                    1.055 * v.powf(1.0 / 2.4) - 0.055
                };
                (v * 255.0).round() as u8
            };
            format!("#{:02x}{:02x}{:02x}", part("r"), part("g"), part("b"))
        }
        "a:hslClr" => {
            let hue = e.attr_f64("hue").unwrap_or(0.0) / 21_600_000.0;
            let (s, l) = (share("sat"), share("lum"));
            let part = |shift: f64| {
                let k = ((hue + shift) * 12.0).rem_euclid(12.0);
                let v = l - s * l.min(1.0 - l) * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0);
                (v.clamp(0.0, 1.0) * 255.0).round() as u8
            };
            format!(
                "#{:02x}{:02x}{:02x}",
                part(0.0),
                part(8.0 / 12.0),
                part(4.0 / 12.0)
            )
        }
        _ => return None,
    };
    for change in e.elements() {
        let name = change.name.trim_start_matches("a:");
        let value = change.attr("val").unwrap_or("1").trim_end_matches('%');
        // Values can only be numbers. Anything else would break the notation.
        if name.bytes().all(|b| b.is_ascii_alphabetic()) && number(value).is_some() {
            let _ = write!(out, ";{name}={value}");
        }
    }
    Some(out)
}

fn hex(text: &str) -> Option<String> {
    (text.len() == 6 && text.bytes().all(|b| b.is_ascii_hexdigit()))
        .then(|| format!("#{}", text.to_ascii_lowercase()))
}

fn preset_color(name: &str) -> &'static str {
    match name {
        "white" => "#ffffff",
        "red" => "#ff0000",
        "green" => "#008000",
        "blue" => "#0000ff",
        "yellow" => "#ffff00",
        "orange" => "#ffa500",
        "purple" => "#800080",
        "gray" | "grey" => "#808080",
        "lightGray" | "ltGray" => "#d3d3d3",
        "darkGray" | "dkGray" => "#a9a9a9",
        "silver" => "#c0c0c0",
        "cyan" | "aqua" => "#00ffff",
        "magenta" | "fuchsia" => "#ff00ff",
        "navy" => "#000080",
        "teal" => "#008080",
        "maroon" => "#800000",
        "olive" => "#808000",
        "lime" => "#00ff00",
        "brown" => "#a52a2a",
        "pink" => "#ffc0cb",
        "gold" => "#ffd700",
        _ => "#000000",
    }
}

const SCHEME: [&str; 12] = [
    "dk1", "lt1", "dk2", "lt2", "accent1", "accent2", "accent3", "accent4", "accent5", "accent6",
    "hlink", "folHlink",
];

pub fn color_element(color: &str) -> Element {
    let mut parts = color.split(';');
    let base = parts.next().unwrap_or("dk1");
    let mut e = if let Some(rgb) = base.strip_prefix('#').filter(|h| hex(h).is_some()) {
        Element::new("a:srgbClr").with("val", rgb.to_ascii_uppercase())
    } else {
        // Themes name the main colours by use in slides.
        let name = match base {
            "dk1" => "tx1",
            "lt1" => "bg1",
            "dk2" => "tx2",
            "lt2" => "bg2",
            other if SCHEME.contains(&other) => other,
            _ => "tx1",
        };
        Element::new("a:schemeClr").with("val", name)
    };
    for part in parts {
        if let Some((name, value)) = part.split_once('=')
            && !name.is_empty()
            && name.bytes().all(|b| b.is_ascii_alphabetic())
            && number(value).is_some()
        {
            e = e.push(Element::new(&format!("a:{name}")).with("val", value));
        }
    }
    e
}

pub const FILLS: [&str; 6] = [
    "a:noFill",
    "a:solidFill",
    "a:gradFill",
    "a:blipFill",
    "a:pattFill",
    "a:grpFill",
];

/// The fill among the children of `holder`. `image` turns a relationship id into a picture.
pub fn fill(
    holder: &Element,
    colors: &Colors,
    image: &mut dyn FnMut(&str) -> Option<String>,
) -> Option<Fill> {
    let e = holder
        .elements()
        .find(|e| FILLS.contains(&e.name.as_str()))?;
    one_fill(e, colors, image)
}

pub fn one_fill(
    e: &Element,
    colors: &Colors,
    image: &mut dyn FnMut(&str) -> Option<String>,
) -> Option<Fill> {
    Some(match e.name.as_str() {
        "a:noFill" => Fill::None,
        "a:solidFill" => Fill::Solid {
            color: color(e, colors)?,
        },
        "a:gradFill" => {
            let mut stops: Vec<(f64, String)> = e
                .child("a:gsLst")?
                .elements()
                .filter_map(|g| Some((g.attr_f64("pos")? / 100_000.0, color(g, colors)?)))
                .collect();
            stops.sort_by(|a, b| a.0.total_cmp(&b.0));
            if stops.is_empty() {
                return None;
            }
            Fill::Gradient {
                stops,
                angle: e
                    .child("a:lin")
                    .and_then(|l| l.attr_f64("ang"))
                    .map_or(0.0, |a| a / 60_000.0),
                radial: e.child("a:path").is_some(),
            }
        }
        "a:blipFill" => Fill::Image {
            media: image(e.child("a:blip")?.attr("r:embed")?)?,
        },
        // The two colours of a pattern, mostly the second, come close enough to look at.
        "a:pattFill" => Fill::Solid {
            color: e
                .child("a:bgClr")
                .or_else(|| e.child("a:fgClr"))
                .and_then(|c| color(c, colors))?,
        },
        _ => return None,
    })
}

/// `embed` turns a picture into a relationship id.
pub fn fill_element(fill: &Fill, embed: &mut dyn FnMut(&str) -> Option<String>) -> Element {
    match fill {
        Fill::None => Element::new("a:noFill"),
        Fill::Solid { color } => Element::new("a:solidFill").push(color_element(color)),
        Fill::Gradient {
            stops,
            angle,
            radial,
        } => {
            let mut list = Element::new("a:gsLst");
            for (at, color) in stops {
                list = list.push(
                    Element::new("a:gs")
                        .with("pos", (at.clamp(0.0, 1.0) * 100_000.0).round() as i64)
                        .push(color_element(color)),
                );
            }
            let e = Element::new("a:gradFill")
                .with("rotWithShape", 1)
                .push(list);
            if *radial {
                e.push(
                    Element::new("a:path").with("path", "circle").push(
                        Element::new("a:fillToRect")
                            .with("l", 50_000)
                            .with("t", 50_000)
                            .with("r", 50_000)
                            .with("b", 50_000),
                    ),
                )
            } else {
                e.push(
                    Element::new("a:lin")
                        .with("ang", (angle.rem_euclid(360.0) * 60_000.0).round() as i64)
                        .with("scaled", 0),
                )
            }
        }
        Fill::Image { media } => match embed(media) {
            Some(id) => Element::new("a:blipFill")
                .with("rotWithShape", 1)
                .push(Element::new("a:blip").with("r:embed", id))
                .push(Element::new("a:stretch").push(Element::new("a:fillRect"))),
            None => Element::new("a:noFill"),
        },
    }
}

/// An outline. `base` supplies what the element leaves out. `Some(None)` means no line.
pub fn line(e: &Element, base: Option<&Line>, colors: &Colors) -> Option<Option<Line>> {
    let fill = fill(e, colors, &mut |_| None);
    let color = match fill {
        Some(Fill::None) => return Some(None),
        Some(Fill::Solid { color }) => color,
        Some(Fill::Gradient { mut stops, .. }) => stops.swap_remove(0).1,
        _ => base?.color.clone(),
    };
    let end = |name: &str| {
        e.child(name)
            .and_then(|a| a.attr("type"))
            .map(|t| t != "none")
    };
    Some(Some(Line {
        color,
        width: e
            .attr_f64("w")
            .map(emu_to_pt)
            .or(base.map(|b| b.width))
            .unwrap_or(0.75),
        dash: e
            .child("a:prstDash")
            .and_then(|d| d.attr("val"))
            .map(str::to_owned)
            .or_else(|| base.map(|b| b.dash.clone()))
            .unwrap_or_else(|| "solid".into()),
        head: end("a:headEnd").or(base.map(|b| b.head)).unwrap_or(false),
        tail: end("a:tailEnd").or(base.map(|b| b.tail)).unwrap_or(false),
    }))
}

/// Child elements in the order the format demands.
const LINE_ORDER: [&str; 13] = [
    "a:noFill",
    "a:solidFill",
    "a:gradFill",
    "a:pattFill",
    "a:prstDash",
    "a:custDash",
    "a:round",
    "a:bevel",
    "a:miter",
    "a:headEnd",
    "a:tailEnd",
    "a:extLst",
    "",
];

/// Changes an `<a:ln>`, or makes one, keeping the rest of it.
pub fn write_line(old: Option<&Element>, line: Option<&Line>) -> Element {
    let mut e = old.cloned().unwrap_or_else(|| Element::new("a:ln"));
    let Some(line) = line else {
        put(&mut e, &FILLS, Some(Element::new("a:noFill")), &LINE_ORDER);
        return e;
    };
    e.set_attr("w", pt_to_emu(line.width.clamp(0.0, 1584.0)));
    let solid = Element::new("a:solidFill").push(color_element(&line.color));
    put(&mut e, &FILLS, Some(solid), &LINE_ORDER);
    let dash = Element::new("a:prstDash").with("val", &line.dash);
    put(
        &mut e,
        &["a:prstDash", "a:custDash"],
        Some(dash),
        &LINE_ORDER,
    );
    for (name, on) in [("a:headEnd", line.head), ("a:tailEnd", line.tail)] {
        let was = e
            .child(name)
            .and_then(|a| a.attr("type"))
            .is_some_and(|t| t != "none");
        if was != on {
            let end = Element::new(name).with("type", if on { "triangle" } else { "none" });
            put(&mut e, &[name], Some(end), &LINE_ORDER);
        }
    }
    e
}

/// Replaces the children called `names` with `new`, at the place `order` gives it.
pub fn put(parent: &mut Element, names: &[&str], new: Option<Element>, order: &[&str]) {
    use nex_core::xml::Node;
    parent
        .children
        .retain(|n| !matches!(n, Node::Element(e) if names.contains(&e.name.as_str())));
    let Some(new) = new else { return };
    let rank = |name: &str| order.iter().position(|o| *o == name);
    let mine = rank(&new.name).unwrap_or(order.len());
    let at = parent
        .children
        .iter()
        .position(|n| match n {
            Node::Element(e) => rank(&e.name).unwrap_or(order.len()) > mine,
            Node::Text(_) => false,
        })
        .unwrap_or(parent.children.len());
    parent.children.insert(at, Node::Element(new));
}

/// Turns a custom outline into an SVG path. Outlines with computed points are not supported.
pub fn custom_path(e: &Element) -> Option<Path> {
    let mut guides: BTreeMap<&str, f64> = BTreeMap::new();
    let list = e.child("a:pathLst")?;
    let first = list.elements().next()?;
    let (w, h) = (
        first.attr_f64("w").filter(|v| *v > 0.0)?,
        first.attr_f64("h").filter(|v| *v > 0.0)?,
    );
    for (name, value) in [
        ("w", w),
        ("h", h),
        ("r", w),
        ("b", h),
        ("l", 0.0),
        ("t", 0.0),
    ] {
        guides.insert(name, value);
    }
    // Office writes simple products such as "*/ 123 w 456" for the points it computes.
    for list in [e.child("a:avLst"), e.child("a:gdLst")]
        .into_iter()
        .flatten()
    {
        for g in list.elements() {
            let words: Vec<&str> = g.attr("fmla")?.split_whitespace().collect();
            let value = |i: usize| -> Option<f64> {
                let word = words.get(i)?;
                number(word).or_else(|| guides.get(word).copied())
            };
            let result = match *words.first()? {
                "val" => value(1)?,
                "*/" => value(1)? * value(2)? / value(3).filter(|v| *v != 0.0)?,
                "+-" => value(1)? + value(2)? - value(3)?,
                "+/" => (value(1)? + value(2)?) / value(3).filter(|v| *v != 0.0)?,
                _ => return None,
            };
            guides.insert(g.attr("name")?, result);
        }
    }
    let point = |text: &str| -> Option<f64> {
        number(text)
            .or_else(|| guides.get(text).copied())
            .filter(|v: &f64| v.is_finite())
    };
    let mut d = String::new();
    for path in list.elements().filter(|p| p.attr("fill") != Some("none")) {
        // Each outline has its own scale. All are brought to that of the first.
        let (sx, sy) = (
            path.attr_f64("w")
                .filter(|v| *v > 0.0)
                .map_or(1.0, |v| w / v),
            path.attr_f64("h")
                .filter(|v| *v > 0.0)
                .map_or(1.0, |v| h / v),
        );
        let mut now = (0.0, 0.0);
        for step in path.elements() {
            let points: Vec<(f64, f64)> = step
                .elements()
                .map(|p| Some((point(p.attr("x")?)? * sx, point(p.attr("y")?)? * sy)))
                .collect::<Option<_>>()?;
            let letter = match step.name.as_str() {
                "a:moveTo" => 'M',
                "a:lnTo" => 'L',
                "a:cubicBezTo" if points.len() == 3 => 'C',
                "a:quadBezTo" if points.len() == 2 => 'Q',
                "a:close" => 'Z',
                "a:arcTo" => {
                    let (rx, ry) = (point(step.attr("wR")?)? * sx, point(step.attr("hR")?)? * sy);
                    let start = (point(step.attr("stAng")?)? / 60_000.0).to_radians();
                    let sweep = (point(step.attr("swAng")?)? / 60_000.0).to_radians();
                    let centre = (now.0 - rx * start.cos(), now.1 - ry * start.sin());
                    // A full turn starts and ends in one point, which one arc cannot draw.
                    for half in [0.5, 1.0] {
                        let angle = start + sweep * half;
                        now = (centre.0 + rx * angle.cos(), centre.1 + ry * angle.sin());
                        let _ = write!(
                            d,
                            "A{rx:.1} {ry:.1} 0 {} {} {:.1} {:.1}",
                            u8::from(sweep.abs() / 2.0 > std::f64::consts::PI),
                            u8::from(sweep > 0.0),
                            now.0,
                            now.1
                        );
                    }
                    continue;
                }
                _ => return None,
            };
            d.push(letter);
            for (i, (x, y)) in points.iter().enumerate() {
                let _ = write!(d, "{}{x:.1} {y:.1}", if i > 0 { " " } else { "" });
                now = (*x, *y);
            }
        }
    }
    (!d.is_empty()).then_some(Path { w, h, d })
}
