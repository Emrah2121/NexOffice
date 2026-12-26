//! Styles, numbering and theme fonts, resolved for display.

use std::collections::{BTreeMap, HashMap};

use nex_core::Package;
use nex_core::units::twips_to_pt;
use nex_core::xml::Element;

use crate::model::{ListLevel, StyleInfo};
use crate::props::{Fonts, ParaProps, RunProps, on_off};

#[derive(Debug, Default)]
pub struct Styles {
    pub list: Vec<StyleInfo>,
    pub default_id: String,
    /// Numbering that comes from a paragraph style.
    pub numbering: HashMap<String, (String, u8)>,
}

pub fn read_fonts(package: &Package, theme_part: Option<&str>) -> Fonts {
    let mut fonts = Fonts::default();
    let Some(theme) = theme_part.and_then(|p| package.read_xml(p).ok()) else {
        return fonts;
    };
    let Some(scheme) = theme.find("a:fontScheme") else {
        return fonts;
    };
    for (tag, key) in [("a:majorFont", "major"), ("a:minorFont", "minor")] {
        let face = |name: &str| {
            scheme
                .path(&[tag, name])
                .and_then(|e| e.attr("typeface"))
                .filter(|t| !t.is_empty())
                .map(str::to_owned)
        };
        if let Some(latin) = face("a:latin") {
            fonts.theme.insert(format!("{key}HAnsi"), latin.clone());
            fonts.theme.insert(format!("{key}Ascii"), latin);
        }
        if let Some(cs) = face("a:cs") {
            fonts.theme.insert(format!("{key}Bidi"), cs);
        }
    }
    fonts
}

pub fn read_styles(root: &Element, fonts: &Fonts) -> Styles {
    let mut base = StyleInfo::default();
    if let Some(defaults) = root.child("w:docDefaults") {
        if let Some(rpr) = defaults.path(&["w:rPrDefault", "w:rPr"]) {
            merge_run(&mut base, &RunProps::read(rpr, fonts));
        }
        if let Some(ppr) = defaults.path(&["w:pPrDefault", "w:pPr"]) {
            merge_para(&mut base, ppr);
        }
    }
    let paragraph_styles: HashMap<&str, &Element> = root
        .elements()
        .filter(|e| e.name == "w:style" && e.attr("w:type") == Some("paragraph"))
        .filter_map(|e| Some((e.attr("w:styleId")?, e)))
        .collect();
    let mut result = Styles::default();
    for style in root
        .elements()
        .filter(|e| e.name == "w:style" && e.attr("w:type") == Some("paragraph"))
    {
        let Some(id) = style.attr("w:styleId") else {
            continue;
        };
        if matches!(style.attr("w:default"), Some("1" | "true")) {
            result.default_id = id.to_owned();
        }
        // Walk to the root of the inheritance chain, tolerating cycles.
        let mut chain = vec![style];
        while let Some(parent) = chain
            .last()
            .and_then(|s| s.child("w:basedOn"))
            .and_then(|e| e.attr("w:val"))
            .and_then(|id| paragraph_styles.get(id))
        {
            if chain.len() > 20 || chain.iter().any(|s| std::ptr::eq(*s, *parent)) {
                break;
            }
            chain.push(parent);
        }
        let mut info = base.clone();
        let mut numbering = None;
        for element in chain.iter().rev() {
            if let Some(rpr) = element.child("w:rPr") {
                merge_run(&mut info, &RunProps::read(rpr, fonts));
            }
            if let Some(ppr) = element.child("w:pPr") {
                merge_para(&mut info, ppr);
                if let Some(numpr) = ppr.child("w:numPr") {
                    // In a style the level may be given without the id, and the reverse.
                    let read = ParaProps::read(ppr).list;
                    if let Some(list) = read {
                        numbering = Some(list);
                    } else if let (Some((_, level)), Some(new)) = (
                        numbering.as_mut(),
                        numpr.child("w:ilvl").and_then(|e| e.attr_f64("w:val")),
                    ) {
                        *level = new.clamp(0.0, 8.0) as u8;
                    }
                }
            }
        }
        if let Some(list) = numbering.filter(|(id, _)| id != "0") {
            result.numbering.insert(id.to_owned(), list);
        }
        info.id = id.to_owned();
        info.name = style
            .child("w:name")
            .and_then(|e| e.attr("w:val"))
            .unwrap_or(id)
            .to_owned();
        result.list.push(info);
    }
    if result.default_id.is_empty() {
        base.id = "Normal".into();
        base.name = "Normal".into();
        result.default_id.clone_from(&base.id);
        if !result.list.iter().any(|s| s.id == base.id) {
            result.list.push(base);
        }
    }
    result
}

fn merge_run(info: &mut StyleInfo, run: &RunProps) {
    if let Some(font) = &run.font {
        info.font = Some(font.clone());
    }
    if run.size.is_some() {
        info.size = run.size;
    }
    if let Some(bold) = run.bold {
        info.bold = bold;
    }
    if let Some(italic) = run.italic {
        info.italic = italic;
    }
    if let Some(underline) = &run.underline {
        info.underline = underline != "none";
    }
    if run.color.is_some() {
        info.color.clone_from(&run.color);
    }
}

fn merge_para(info: &mut StyleInfo, ppr: &Element) {
    let props = ParaProps::read(ppr);
    if props.align.is_some() {
        info.align = props.align;
    }
    info.before = props.before.unwrap_or(info.before);
    info.after = props.after.unwrap_or(info.after);
    info.line = props.line.or(info.line);
    info.indent = props.indent.unwrap_or(info.indent);
    info.indent_right = props.indent_right.unwrap_or(info.indent_right);
    info.first_line = props.first_line.unwrap_or(info.first_line);
    if let Some(level) = ppr.child("w:outlineLvl").and_then(|e| e.attr_f64("w:val")) {
        info.outline = (0.0..9.0).contains(&level).then_some(level as u8);
    }
    if let Some(contextual) = ppr.child("w:contextualSpacing") {
        info.contextual = on_off(contextual);
    }
}

pub fn read_numbering(root: &Element) -> BTreeMap<String, Vec<ListLevel>> {
    let id_of = |e: &Element, name: &str| e.attr(name).map(str::to_owned);
    let abstracts: HashMap<String, &Element> = root
        .elements()
        .filter(|e| e.name == "w:abstractNum")
        .filter_map(|e| Some((id_of(e, "w:abstractNumId")?, e)))
        .collect();
    let mut lists = BTreeMap::new();
    for num in root.elements().filter(|e| e.name == "w:num") {
        let (Some(id), Some(definition)) = (
            id_of(num, "w:numId"),
            num.child("w:abstractNumId")
                .and_then(|e| e.attr("w:val"))
                .and_then(|a| abstracts.get(a)),
        ) else {
            continue;
        };
        let mut levels: Vec<ListLevel> = definition
            .elements()
            .filter(|e| e.name == "w:lvl")
            .take(9)
            .map(read_level)
            .collect();
        for change in num.elements().filter(|e| e.name == "w:lvlOverride") {
            let at = change.attr_f64("w:ilvl").unwrap_or(0.0).max(0.0) as usize;
            if let Some(level) = levels.get_mut(at) {
                if let Some(replacement) = change.child("w:lvl") {
                    *level = read_level(replacement);
                }
                if let Some(start) = change
                    .child("w:startOverride")
                    .and_then(|e| e.attr_f64("w:val"))
                {
                    level.start = start as i64;
                }
            }
        }
        lists.insert(id, levels);
    }
    lists
}

fn read_level(level: &Element) -> ListLevel {
    let value = |name: &str| level.child(name).and_then(|e| e.attr("w:val"));
    let format = value("w:numFmt").unwrap_or("decimal");
    let mut text = value("w:lvlText").unwrap_or_default().to_owned();
    if format == "bullet" {
        // Symbol-font code points are not real characters; show the usual equivalents.
        text = match text.chars().next() {
            Some('\u{f0b7}' | '\u{b7}') | None => "•".into(),
            Some('\u{f0a7}') => "▪".into(),
            Some('\u{f0d8}') => "➢".into(),
            Some('\u{f0fc}') => "✓".into(),
            Some('\u{f076}') => "❖".into(),
            Some('o') => "◦".into(),
            Some('\u{e000}'..='\u{f8ff}') => "•".into(),
            Some(_) => text,
        };
    }
    let ind = level.path(&["w:pPr", "w:ind"]);
    let pt = |names: [&str; 2]| {
        names
            .iter()
            .find_map(|n| ind.and_then(|i| i.attr_f64(n)))
            .map(twips_to_pt)
    };
    ListLevel {
        format: format.into(),
        text,
        start: value("w:start").and_then(|v| v.parse().ok()).unwrap_or(1),
        indent: pt(["w:left", "w:start"]).unwrap_or(36.0),
        hanging: pt(["w:hanging", "w:hanging"]).unwrap_or(18.0),
    }
}
