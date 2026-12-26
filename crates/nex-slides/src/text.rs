//! Text bodies: `<p:txBody>` to the model and back.

use nex_core::opc::Relationships;
use nex_core::units::{emu_to_pt, pt_to_emu};
use nex_core::xml::{self, Element, Node, number};

use crate::draw::{self, Colors, put};
use crate::model::{
    Align, Anchor, Bullet, Fit, Level, ParaProps, Paragraph, Run, RunProps, Spacing, TextBody,
    TextStyle,
};

const PARA_ORDER: [&str; 17] = [
    "a:lnSpc",
    "a:spcBef",
    "a:spcAft",
    "a:buClrTx",
    "a:buClr",
    "a:buSzTx",
    "a:buSzPct",
    "a:buSzPts",
    "a:buFontTx",
    "a:buFont",
    "a:buNone",
    "a:buAutoNum",
    "a:buChar",
    "a:buBlip",
    "a:tabLst",
    "a:defRPr",
    "a:extLst",
];
const RUN_ORDER: [&str; 22] = [
    "a:ln",
    "a:noFill",
    "a:solidFill",
    "a:gradFill",
    "a:blipFill",
    "a:pattFill",
    "a:grpFill",
    "a:effectLst",
    "a:effectDag",
    "a:highlight",
    "a:uLnTx",
    "a:uLn",
    "a:uFillTx",
    "a:uFill",
    "a:latin",
    "a:ea",
    "a:cs",
    "a:sym",
    "a:hlinkClick",
    "a:hlinkMouseOver",
    "a:rtl",
    "a:extLst",
];

fn spacing(holder: Option<&Element>) -> Option<Spacing> {
    let e = holder?.elements().next()?;
    match e.name.as_str() {
        "a:spcPct" => {
            let raw = e.attr("val")?;
            let share = match raw.strip_suffix('%') {
                Some(p) => number(p)? / 100.0,
                None => number(raw)? / 100_000.0,
            };
            Some(Spacing::Lines(share))
        }
        "a:spcPts" => Some(Spacing::Points(e.attr_f64("val")? / 100.0)),
        _ => None,
    }
}

fn spacing_element(name: &str, value: Spacing) -> Element {
    Element::new(name).push(match value {
        Spacing::Lines(v) => {
            Element::new("a:spcPct").with("val", (v.clamp(0.0, 132.0) * 100_000.0).round() as i64)
        }
        Spacing::Points(v) => {
            Element::new("a:spcPts").with("val", (v.clamp(0.0, 1584.0) * 100.0).round() as i64)
        }
    })
}

pub fn para_props(e: &Element, colors: &Colors) -> ParaProps {
    let bullet = e.elements().find_map(|b| match b.name.as_str() {
        "a:buNone" => Some(Bullet::None),
        "a:buChar" => Some(Bullet::Char {
            text: b.attr("char").unwrap_or("•").to_owned(),
        }),
        "a:buAutoNum" => Some(Bullet::Number {
            style: b.attr("type").unwrap_or("arabicPeriod").to_owned(),
            start: b.attr("startAt").and_then(|s| s.parse().ok()).unwrap_or(1),
        }),
        // A picture is shown as a dot.
        "a:buBlip" => Some(Bullet::Char { text: "•".into() }),
        _ => None,
    });
    ParaProps {
        align: e.attr("algn").and_then(|a| match a {
            "l" => Some(Align::Left),
            "ctr" => Some(Align::Center),
            "r" => Some(Align::Right),
            "just" | "justLow" | "dist" | "thaiDist" => Some(Align::Justify),
            _ => None,
        }),
        margin: e.attr_f64("marL").map(emu_to_pt),
        indent: e.attr_f64("indent").map(emu_to_pt),
        line: spacing(e.child("a:lnSpc")),
        before: spacing(e.child("a:spcBef")),
        after: spacing(e.child("a:spcAft")),
        bullet,
        bullet_color: e.child("a:buClr").and_then(|c| draw::color(c, colors)),
        bullet_font: e
            .child("a:buFont")
            .and_then(|f| f.attr("typeface"))
            .map(str::to_owned),
        bullet_size: e
            .child("a:buSzPct")
            .and_then(|s| s.attr("val"))
            .and_then(|v| match v.strip_suffix('%') {
                Some(p) => number(p).map(|p| p / 100.0),
                None => number(v).map(|p| p / 100_000.0),
            }),
    }
}

/// Changes a `<a:pPr>` so that it says what the model says.
fn write_para(paragraph: &Paragraph, colors: &Colors) -> Element {
    let mut e = paragraph
        .xml
        .as_deref()
        .and_then(|x| xml::parse_fragment(x).ok())
        .filter(|e| e.name == "a:pPr")
        .unwrap_or_else(|| Element::new("a:pPr"));
    e.attrs.retain(|(n, _)| n != "lvl");
    if paragraph.level > 0 {
        e.set_attr("lvl", paragraph.level.min(8));
    }
    let (old, new) = (para_props(&e, colors), &paragraph.props);
    if old.align != new.align {
        e.attrs.retain(|(n, _)| n != "algn");
        if let Some(align) = new.align {
            e.set_attr(
                "algn",
                match align {
                    Align::Left => "l",
                    Align::Center => "ctr",
                    Align::Right => "r",
                    Align::Justify => "just",
                },
            );
        }
    }
    for (name, old, new, low) in [
        ("marL", old.margin, new.margin, 0.0),
        ("indent", old.indent, new.indent, -4032.0),
    ] {
        if old != new {
            e.attrs.retain(|(n, _)| n != name);
            if let Some(v) = new {
                e.set_attr(name, pt_to_emu(v.clamp(low, 4032.0)));
            }
        }
    }
    for (name, old, new) in [
        ("a:lnSpc", old.line, new.line),
        ("a:spcBef", old.before, new.before),
        ("a:spcAft", old.after, new.after),
    ] {
        if old != new {
            put(
                &mut e,
                &[name],
                new.map(|v| spacing_element(name, v)),
                &PARA_ORDER,
            );
        }
    }
    if old.bullet_color != new.bullet_color {
        let color = new
            .bullet_color
            .as_ref()
            .map(|c| Element::new("a:buClr").push(draw::color_element(c)));
        put(&mut e, &["a:buClr", "a:buClrTx"], color, &PARA_ORDER);
    }
    if old.bullet_size != new.bullet_size {
        let size = new.bullet_size.map(|s| {
            Element::new("a:buSzPct").with("val", (s.clamp(0.25, 4.0) * 100_000.0).round() as i64)
        });
        put(
            &mut e,
            &["a:buSzPct", "a:buSzPts", "a:buSzTx"],
            size,
            &PARA_ORDER,
        );
    }
    if old.bullet_font != new.bullet_font {
        let font = new
            .bullet_font
            .as_ref()
            .map(|f| Element::new("a:buFont").with("typeface", f));
        put(&mut e, &["a:buFont", "a:buFontTx"], font, &PARA_ORDER);
    }
    if old.bullet != new.bullet {
        let bullet = new.bullet.as_ref().map(|b| match b {
            Bullet::None => Element::new("a:buNone"),
            Bullet::Char { text } => Element::new("a:buChar").with("char", text),
            Bullet::Number { style, start } => {
                let e = Element::new("a:buAutoNum").with("type", style);
                if *start > 1 {
                    e.with("startAt", (*start).min(32_767))
                } else {
                    e
                }
            }
        });
        put(
            &mut e,
            &["a:buNone", "a:buChar", "a:buAutoNum", "a:buBlip"],
            bullet,
            &PARA_ORDER,
        );
    }
    e
}

pub fn run_props(e: &Element, colors: &Colors) -> RunProps {
    let flag = |name: &str| e.attr(name).map(|v| matches!(v, "1" | "true" | "on"));
    let color = match draw::fill(e, colors, &mut |_| None) {
        Some(crate::model::Fill::Solid { color }) => Some(color),
        Some(crate::model::Fill::Gradient { mut stops, .. }) => Some(stops.swap_remove(0).1),
        _ => None,
    };
    RunProps {
        size: e.attr_f64("sz").map(|s| s / 100.0),
        bold: flag("b"),
        italic: flag("i"),
        underline: e.attr("u").map(|u| u != "none"),
        strike: e.attr("strike").map(|s| s != "noStrike"),
        caps: e.attr("cap").map(|c| c == "all"),
        color,
        font: e
            .child("a:latin")
            .and_then(|f| f.attr("typeface"))
            .map(str::to_owned),
        shift: e
            .attr("baseline")
            .and_then(|b| number(b.trim_end_matches('%')))
            .map(|b| b / 100_000.0),
        tracking: e.attr_f64("spc").map(|s| s / 100.0),
    }
}

/// Changes a `<a:rPr>` (or `<a:endParaRPr>`) so that it says what the model says.
fn write_run(name: &str, run: &Run, colors: &Colors, rels: &mut Relationships) -> Element {
    let mut e = run
        .xml
        .as_deref()
        .and_then(|x| xml::parse_fragment(x).ok())
        .filter(|e| e.name == "a:rPr" || e.name == "a:endParaRPr")
        .unwrap_or_else(|| Element::new(name));
    e.name = name.into();
    let (old, new) = (run_props(&e, colors), &run.props);
    let mut attr = |name: &str, value: Option<String>| {
        e.attrs.retain(|(n, _)| n != name);
        if let Some(value) = value {
            e.set_attr(name, value);
        }
    };
    let flag = |v: Option<bool>| v.map(|v| u8::from(v).to_string());
    if old.size != new.size {
        attr(
            "sz",
            new.size
                .map(|s| ((s.clamp(1.0, 4000.0) * 100.0).round() as i64).to_string()),
        );
    }
    if old.bold != new.bold {
        attr("b", flag(new.bold));
    }
    if old.italic != new.italic {
        attr("i", flag(new.italic));
    }
    if old.underline != new.underline {
        attr(
            "u",
            new.underline.map(|u| if u { "sng" } else { "none" }.into()),
        );
    }
    if old.strike != new.strike {
        attr(
            "strike",
            new.strike
                .map(|s| if s { "sngStrike" } else { "noStrike" }.into()),
        );
    }
    if old.caps != new.caps {
        attr(
            "cap",
            new.caps.map(|c| if c { "all" } else { "none" }.into()),
        );
    }
    if old.shift != new.shift {
        attr(
            "baseline",
            new.shift
                .map(|s| ((s * 100_000.0).round() as i64).to_string()),
        );
    }
    if old.tracking != new.tracking {
        attr(
            "spc",
            new.tracking
                .map(|s| ((s.clamp(-4000.0, 4000.0) * 100.0).round() as i64).to_string()),
        );
    }
    if old.color != new.color {
        let fill = new
            .color
            .as_ref()
            .map(|c| Element::new("a:solidFill").push(draw::color_element(c)));
        put(&mut e, &draw::FILLS, fill, &RUN_ORDER);
    }
    if old.font != new.font {
        let font = |name: &str| {
            new.font
                .as_ref()
                .map(|f| Element::new(name).with("typeface", f))
        };
        put(&mut e, &["a:latin"], font("a:latin"), &RUN_ORDER);
        // The theme's fonts for other scripts have names of their own.
        let own = new.font.as_ref().is_none_or(|f| !f.starts_with('+'));
        put(
            &mut e,
            &["a:cs"],
            own.then(|| font("a:cs")).flatten(),
            &RUN_ORDER,
        );
    }
    // Jumps copied from another slide lead nowhere here.
    e.children.retain(|n| match n {
        Node::Element(h) if h.name == "a:hlinkClick" || h.name == "a:hlinkMouseOver" => {
            h.attr("r:id").is_none_or(|id| {
                id.is_empty()
                    || rels.get(id).is_some_and(|r| {
                        r.kind.ends_with("/hyperlink") || r.kind.ends_with("/slide")
                    })
            })
        }
        _ => true,
    });
    // Links are relationships of the slide, so they are made anew for the slide being written.
    let current = e
        .child("a:hlinkClick")
        .and_then(|h| h.attr("r:id"))
        .and_then(|id| rels.get(id))
        .filter(|r| r.external)
        .map(|r| r.target.clone());
    if current != run.link || run.link.is_some() {
        let link = run.link.as_ref().map(|target| {
            Element::new("a:hlinkClick").with("r:id", rels.ensure("hyperlink", target, true))
        });
        if link.is_some() || current.is_some() {
            put(&mut e, &["a:hlinkClick"], link, &RUN_ORDER);
        }
    }
    e
}

/// The text levels in `<a:lstStyle>`, `<p:titleStyle>` and the like.
pub fn levels(e: &Element, colors: &Colors) -> TextStyle {
    let read = |name: &str| {
        e.child(name).map_or_else(Level::default, |l| Level {
            para: para_props(l, colors),
            run: l
                .child("a:defRPr")
                .map_or_else(RunProps::default, |r| run_props(r, colors)),
        })
    };
    let all = read("a:defPPr");
    TextStyle(
        (1..=9)
            .map(|n| {
                let mut level = read(&format!("a:lvl{n}pPr"));
                level.para.or(&all.para);
                level.run.or(&all.run);
                level
            })
            .collect(),
    )
}

/// Fills in from `base` what `style` leaves open.
pub fn overlay(style: &mut TextStyle, base: &TextStyle) {
    style.0.resize_with(9, Level::default);
    for (level, base) in style.0.iter_mut().zip(&base.0) {
        level.para.or(&base.para);
        level.run.or(&base.run);
    }
}

/// Reads `<a:bodyPr>` over what a placeholder provides.
pub fn body(e: Option<&Element>, base: &TextBody) -> TextBody {
    let mut body = TextBody {
        paragraphs: Vec::new(),
        ..base.clone()
    };
    let Some(e) = e else { return body };
    for (i, name) in ["lIns", "tIns", "rIns", "bIns"].iter().enumerate() {
        if let Some(v) = e.attr_f64(name) {
            body.insets[i] = emu_to_pt(v);
        }
    }
    match e.attr("anchor") {
        Some("t") => body.anchor = Anchor::Top,
        Some("ctr") => body.anchor = Anchor::Middle,
        Some("b") => body.anchor = Anchor::Bottom,
        _ => {}
    }
    if let Some(wrap) = e.attr("wrap") {
        body.wrap = wrap != "none";
    }
    if let Some(turn) = e.attr("vert") {
        body.turn = match turn {
            "vert" | "eaVert" | "wordArtVert" => 90,
            "vert270" => 270,
            _ => 0,
        };
    }
    for f in e.elements() {
        let share = |name: &str| f.attr_f64(name).map(|v| v / 100_000.0);
        match f.name.as_str() {
            "a:noAutofit" => (body.fit, body.scale, body.tighten) = (Fit::None, 1.0, 0.0),
            "a:spAutoFit" => (body.fit, body.scale, body.tighten) = (Fit::Grow, 1.0, 0.0),
            "a:normAutofit" => {
                body.fit = Fit::Shrink;
                body.scale = share("fontScale").unwrap_or(1.0).clamp(0.1, 1.0);
                body.tighten = share("lnSpcReduction").unwrap_or(0.0).clamp(0.0, 0.9);
            }
            _ => {}
        }
    }
    body
}

/// The paragraphs of a text body. `rels` resolves links.
pub fn paragraphs(e: &Element, colors: &Colors, rels: &Relationships) -> Vec<Paragraph> {
    e.elements()
        .filter(|p| p.name == "a:p")
        .map(|p| {
            let mut out = Paragraph::default();
            for child in p.elements() {
                match child.name.as_str() {
                    "a:pPr" => {
                        out.level = child.attr_f64("lvl").map_or(0, |l| l as usize).min(8);
                        out.props = para_props(child, colors);
                        if !(child.attrs.is_empty() && child.children.is_empty()) {
                            out.xml = Some(child.to_xml());
                        }
                    }
                    "a:r" | "a:fld" => {
                        let mut run = run(child.child("a:rPr"), colors, rels);
                        run.text = child
                            .child("a:t")
                            .map(Element::text_content)
                            .unwrap_or_default();
                        if child.name == "a:fld" {
                            run.field = Some(child.attr("type").unwrap_or("").to_owned());
                        }
                        out.runs.push(run);
                    }
                    "a:br" => {
                        let mut run = run(child.child("a:rPr"), colors, rels);
                        run.text = "\n".into();
                        out.runs.push(run);
                    }
                    "a:endParaRPr" => {
                        let end = run(Some(child), colors, rels);
                        out.end = Some(Box::new(end));
                    }
                    _ => out.runs.push(Run {
                        text: child.text_content(),
                        kept: Some(child.to_xml()),
                        ..Run::default()
                    }),
                }
            }
            out
        })
        .collect()
}

fn run(e: Option<&Element>, colors: &Colors, rels: &Relationships) -> Run {
    let Some(e) = e else { return Run::default() };
    Run {
        props: run_props(e, colors),
        link: e
            .child("a:hlinkClick")
            .and_then(|h| h.attr("r:id"))
            .and_then(|id| rels.get(id))
            .filter(|r| r.external)
            .map(|r| r.target.clone()),
        xml: (!(e.attrs.is_empty() && e.children.is_empty())).then(|| e.to_xml()),
        ..Run::default()
    }
}

/// Changes the text body of a shape. `base` is what the shape said before.
pub fn write_body(
    old: Option<&Element>,
    name: &str,
    text: &TextBody,
    base: Option<&TextBody>,
    colors: &Colors,
    rels: &mut Relationships,
) -> Element {
    let mut e = old.cloned().unwrap_or_else(|| {
        Element::new(name)
            .push(Element::new("a:bodyPr"))
            .push(Element::new("a:lstStyle"))
    });
    if let Some(props) = e.child_mut("a:bodyPr") {
        write_body_props(props, text, base);
    }
    if base.is_some_and(|b| b.paragraphs == text.paragraphs) {
        return e;
    }
    e.children
        .retain(|n| !matches!(n, Node::Element(p) if p.name == "a:p"));
    for paragraph in &text.paragraphs {
        e = e.push(write_paragraph(paragraph, colors, rels));
    }
    // A text body without a paragraph is not valid.
    if text.paragraphs.is_empty() {
        e = e.push(Element::new("a:p"));
    }
    e
}

fn write_body_props(e: &mut Element, text: &TextBody, base: Option<&TextBody>) {
    let same = |test: fn(&TextBody, &TextBody) -> bool| base.is_some_and(|b| test(b, text));
    if !same(|a, b| a.insets == b.insets) {
        for (name, v) in ["lIns", "tIns", "rIns", "bIns"].iter().zip(text.insets) {
            e.set_attr(name, pt_to_emu(v.clamp(0.0, 4000.0)));
        }
    }
    if !same(|a, b| a.anchor == b.anchor) {
        e.set_attr(
            "anchor",
            match text.anchor {
                Anchor::Top => "t",
                Anchor::Middle => "ctr",
                Anchor::Bottom => "b",
            },
        );
    }
    if !same(|a, b| a.wrap == b.wrap) {
        e.set_attr("wrap", if text.wrap { "square" } else { "none" });
    }
    if !same(|a, b| (a.fit, a.scale, a.tighten) == (b.fit, b.scale, b.tighten)) {
        let fit = match text.fit {
            Fit::None => Element::new("a:noAutofit"),
            Fit::Grow => Element::new("a:spAutoFit"),
            Fit::Shrink => {
                let mut fit = Element::new("a:normAutofit");
                if text.scale < 1.0 {
                    fit.set_attr("fontScale", (text.scale * 100_000.0).round() as i64);
                }
                if text.tighten > 0.0 {
                    fit.set_attr("lnSpcReduction", (text.tighten * 100_000.0).round() as i64);
                }
                fit
            }
        };
        put(
            e,
            &["a:noAutofit", "a:normAutofit", "a:spAutoFit"],
            Some(fit),
            &[
                "a:prstTxWarp",
                "a:noAutofit",
                "a:normAutofit",
                "a:spAutoFit",
                "a:scene3d",
                "a:sp3d",
                "a:flatTx",
                "a:extLst",
            ],
        );
    }
}

fn write_paragraph(paragraph: &Paragraph, colors: &Colors, rels: &mut Relationships) -> Element {
    let mut e = Element::new("a:p");
    let props = write_para(paragraph, colors);
    if !(props.attrs.is_empty() && props.children.is_empty()) {
        e = e.push(props);
    }
    for run in &paragraph.runs {
        if let Some(kept) = &run.kept {
            if let Ok(kept) = xml::parse_fragment(kept) {
                e = e.push(kept);
            }
            continue;
        }
        if run.field.is_some() && !run.text.contains('\n') {
            let kind = run.field.as_deref().unwrap_or("slidenum");
            e = e.push(
                Element::new("a:fld")
                    .with("id", "{B6F15528-21DE-4FAA-801E-634DDDAF4B2B}")
                    .with("type", kind)
                    .push(write_run("a:rPr", run, colors, rels))
                    .push(Element::new("a:t").text(&run.text)),
            );
            continue;
        }
        for (i, text) in run.text.split('\n').enumerate() {
            if i > 0 {
                e = e.push(Element::new("a:br").push(write_run("a:rPr", run, colors, rels)));
            }
            if !text.is_empty() {
                e = e.push(
                    Element::new("a:r")
                        .push(write_run("a:rPr", run, colors, rels))
                        .push(Element::new("a:t").text(text)),
                );
            }
        }
    }
    if let Some(end) = &paragraph.end {
        e = e.push(write_run("a:endParaRPr", end, colors, rels));
    }
    e
}
