//! PPTX to the model.

use std::collections::{BTreeMap, HashMap};

use nex_core::opc::{Relationships, resolve};
use nex_core::units::{emu_to_pt, round2};
use nex_core::xml::{Element, number};
use nex_core::{Error, MediaStore, Package, Result};

use crate::draw::{self, Colors};
use crate::model::{
    Anchor, Deck, Fill, Kind, Layout, Line, Object, Origin, Placeholder, Slide, TextBody,
    TextStyle, Theme,
};
use crate::table;
use crate::text;

const MAX_SLIDES: usize = 5000;
const MAX_NESTING: usize = 12;

/// Reads a presentation. Images go to `media`. Warnings are for people.
pub fn read_pptx(package: &Package, media: &mut MediaStore) -> Result<(Deck, Vec<String>)> {
    let mut reader = Reader::new(package)?;
    reader.load_images(media);
    let mut slides = Vec::new();
    for (key, part) in reader.slide_parts()? {
        if slides.len() >= MAX_SLIDES {
            return Err(Error::TooLarge(
                "the presentation has too many slides".into(),
            ));
        }
        slides.push(reader.slide(key, &part)?);
    }
    let mut warnings = Vec::new();
    if reader.unreadable > 0 {
        warnings.push(format!(
            "{} pictures use a format NexOffice cannot show. They are kept in the file.",
            reader.unreadable
        ));
    }
    Ok((
        Deck {
            width: reader.size.0,
            height: reader.size.1,
            themes: reader.themes,
            styles: reader.styles,
            text_style: 0,
            layouts: reader.layouts,
            slides,
        },
        warnings,
    ))
}

/// What a placeholder hands down to the shapes that use it.
#[derive(Debug, Clone)]
struct Proto {
    placeholder: Placeholder,
    place: Option<Place>,
    shape: Option<(String, Vec<f64>)>,
    fill: Option<Fill>,
    line: Option<Option<Line>>,
    body: TextBody,
    style: TextStyle,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Place {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    rotation: f64,
    flip_h: bool,
    flip_v: bool,
}

struct Master {
    theme: usize,
    colors: Colors,
    protos: Vec<Proto>,
    title: TextStyle,
    body: TextStyle,
    other: TextStyle,
    fixed: Vec<Object>,
    background: Fill,
}

struct LayoutInfo {
    master: usize,
    colors: Colors,
    protos: Vec<Proto>,
}

/// The formats of a theme that shapes refer to by number.
#[derive(Default)]
struct Formats {
    fills: Vec<Element>,
    lines: Vec<Element>,
    backgrounds: Vec<Element>,
}

pub(crate) struct Reader<'a> {
    package: &'a Package,
    pub main: String,
    pub presentation: Element,
    pub rels: Relationships,
    pub size: (f64, f64),
    pub themes: Vec<Theme>,
    formats: Vec<Formats>,
    pub styles: Vec<TextStyle>,
    pub layouts: Vec<Layout>,
    infos: Vec<LayoutInfo>,
    masters: Vec<Master>,
    /// Picture ids by part name.
    images: HashMap<String, String>,
    unreadable: usize,
    default_text: TextStyle,
    pub tables: table::Styles,
}

/// Everything around a list of shapes that is needed to read it.
struct Context<'c> {
    part: &'c str,
    rels: &'c Relationships,
    colors: &'c Colors,
    theme: usize,
    protos: &'c [Proto],
    /// The master's text styles.
    master: Option<usize>,
}

impl<'a> Reader<'a> {
    pub fn new(package: &'a Package) -> Result<Self> {
        let main = package.main_part()?;
        let presentation = package.read_xml(&main)?;
        if presentation.name != "p:presentation" {
            return Err(Error::malformed("this is not a presentation"));
        }
        let rels = package.relationships(&main)?;
        let size = presentation.child("p:sldSz").map_or((960.0, 540.0), |s| {
            (
                emu_to_pt(s.attr_f64("cx").unwrap_or(12_192_000.0)),
                emu_to_pt(s.attr_f64("cy").unwrap_or(6_858_000.0)),
            )
        });
        if !(36.0..=5000.0).contains(&size.0) || !(36.0..=5000.0).contains(&size.1) {
            return Err(Error::malformed("the slide size is not valid"));
        }
        let default_text = presentation
            .child("p:defaultTextStyle")
            .map_or_else(TextStyle::default, |e| text::levels(e, &Colors::default()));
        let mut reader = Self {
            package,
            tables: table::Styles::read(package, &main, &rels),
            main,
            presentation,
            rels,
            size,
            themes: Vec::new(),
            formats: Vec::new(),
            styles: Vec::new(),
            layouts: Vec::new(),
            infos: Vec::new(),
            masters: Vec::new(),
            images: HashMap::new(),
            unreadable: 0,
            default_text,
        };
        // New text boxes use the first style.
        let mut plain = reader.default_text.clone();
        text::overlay(&mut plain, &fallback());
        reader.styles.push(plain);
        Ok(reader)
    }

    /// Takes every picture of the package that slides, layouts and masters can show.
    pub fn load_images(&mut self, media: &mut MediaStore) {
        let names: Vec<String> = self
            .package
            .names()
            .filter(|n| n.to_ascii_lowercase().starts_with("ppt/media/"))
            .map(str::to_owned)
            .collect();
        for name in names {
            let extension = name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
            let showable = ["png", "jpg", "jpeg", "gif", "bmp", "jfif", "jpe"];
            if !showable.contains(&extension.as_str()) {
                if ["emf", "wmf", "tif", "tiff", "wdp"].contains(&extension.as_str()) {
                    self.unreadable += 1;
                }
                continue;
            }
            match self
                .package
                .read(&name)
                .and_then(|bytes| media.add(bytes, Some(name.clone())))
            {
                Ok(id) => {
                    self.images.insert(name.to_ascii_lowercase(), id);
                }
                Err(_) => self.unreadable += 1,
            }
        }
        media.remember_parts(&self.images);
    }

    /// Uses the pictures found when the file was opened.
    pub fn known_images(&mut self, media: &MediaStore) {
        self.images = media.parts().clone();
    }

    /// Reads all masters and layouts, in the order of the file.
    pub fn load_layouts(&mut self) -> Result<()> {
        let list: Vec<String> = self
            .presentation
            .child("p:sldMasterIdLst")
            .into_iter()
            .flat_map(Element::elements)
            .filter_map(|m| m.attr("r:id"))
            .filter_map(|id| self.rels.get(id))
            .map(|r| resolve(&self.main, &r.target))
            .collect();
        for part in list {
            self.master(&part)?;
        }
        if self.layouts.is_empty() {
            return Err(Error::malformed("the presentation has no slide layouts"));
        }
        Ok(())
    }

    fn master(&mut self, part: &str) -> Result<()> {
        let root = self.package.read_xml(part)?;
        let rels = self.package.relationships(part)?;
        let theme = match rels.of_kind("theme") {
            Some(rel) => self.theme(&resolve(part, &rel.target))?,
            None => return Err(Error::malformed("a slide master has no theme")),
        };
        let mut colors = Colors::default();
        if let Some(map) = root.child("p:clrMap") {
            colors.map = map.attrs.iter().cloned().collect();
        }
        let styles = root.child("p:txStyles");
        let read = |name: &str| {
            let mut style = styles
                .and_then(|s| s.child(name))
                .map_or_else(TextStyle::default, |e| text::levels(e, &colors));
            text::overlay(&mut style, &self.default_text);
            text::overlay(&mut style, &fallback());
            style
        };
        let (title, body, other) = (
            read("p:titleStyle"),
            read("p:bodyStyle"),
            read("p:otherStyle"),
        );
        let index = self.masters.len();
        self.masters.push(Master {
            theme,
            colors: colors.clone(),
            protos: Vec::new(),
            title,
            body,
            other,
            fixed: Vec::new(),
            background: Fill::Solid {
                color: "lt1".into(),
            },
        });
        let context = Context {
            part,
            rels: &rels,
            colors: &colors,
            theme,
            protos: &[],
            master: Some(index),
        };
        let background = self
            .background(&root, &context)
            .unwrap_or_else(|| self.masters[index].background.clone());
        let (protos, fixed, _) = self.shapes_of(&root, &context)?;
        let master = &mut self.masters[index];
        (master.protos, master.fixed, master.background) = (protos, fixed, background);
        let layouts: Vec<String> = root
            .child("p:sldLayoutIdLst")
            .into_iter()
            .flat_map(Element::elements)
            .filter_map(|l| rels.get(l.attr("r:id")?))
            .map(|r| resolve(part, &r.target))
            .collect();
        for layout in layouts {
            self.layout(&layout, index)?;
        }
        Ok(())
    }

    fn layout(&mut self, part: &str, master: usize) -> Result<()> {
        let root = self.package.read_xml(part)?;
        let rels = self.package.relationships(part)?;
        let (theme, colors) = (
            self.masters[master].theme,
            override_colors(&root, &self.masters[master].colors),
        );
        let upper = self.masters[master].protos.clone();
        let context = Context {
            part,
            rels: &rels,
            colors: &colors,
            theme,
            protos: &upper,
            master: Some(master),
        };
        let background = self
            .background(&root, &context)
            .unwrap_or_else(|| self.masters[master].background.clone());
        let (protos, own, placeholders) = self.shapes_of(&root, &context)?;
        let mut fixed = if shown(&root, "showMasterSp") {
            self.masters[master].fixed.clone()
        } else {
            Vec::new()
        };
        fixed.extend(own);
        self.layouts.push(Layout {
            part: part.into(),
            name: root
                .child("p:cSld")
                .and_then(|c| c.attr("name"))
                .unwrap_or("Layout")
                .into(),
            theme,
            background,
            fixed,
            placeholders,
        });
        self.infos.push(LayoutInfo {
            master,
            colors,
            protos,
        });
        Ok(())
    }

    /// Splits the shapes of a master or layout into what it hands down and what it draws.
    #[allow(clippy::type_complexity, reason = "used in two places only")]
    fn shapes_of(
        &mut self,
        root: &Element,
        context: &Context<'_>,
    ) -> Result<(Vec<Proto>, Vec<Object>, Vec<Object>)> {
        let (mut protos, mut fixed, mut placeholders) = (Vec::new(), Vec::new(), Vec::new());
        for (index, e) in shapes(root).enumerate() {
            let Some(object) = self.object(e, index, context, 0)? else {
                continue;
            };
            if let Some(placeholder) = placeholder(e) {
                let upper = find_proto(context.protos, &placeholder);
                protos.push(self.proto(e, placeholder.clone(), upper, context));
                // Dates, footers and numbers only appear on slides that ask for them.
                if !["dt", "ftr", "sldNum", "hdr"].contains(&placeholder.kind.as_str()) {
                    let mut object = Object {
                        from: None,
                        ..object
                    };
                    let prompt = object
                        .text
                        .as_ref()
                        .and_then(|t| t.paragraphs.first())
                        .map(|p| p.runs.iter().map(|r| r.text.as_str()).collect::<String>());
                    object.label = prompt.filter(|p| !p.trim().is_empty());
                    if let Some(text) = &mut object.text {
                        text.paragraphs = vec![crate::model::Paragraph::default()];
                    }
                    placeholders.push(object);
                }
            } else {
                fixed.push(object);
            }
        }
        Ok((protos, fixed, placeholders))
    }

    fn proto(
        &mut self,
        e: &Element,
        placeholder: Placeholder,
        upper: Option<&Proto>,
        context: &Context<'_>,
    ) -> Proto {
        let props = e.child("p:spPr");
        let body = e.child("p:txBody");
        let mut style = body
            .and_then(|b| b.child("a:lstStyle"))
            .map_or_else(TextStyle::default, |l| text::levels(l, context.colors));
        let base = match upper {
            Some(upper) => upper.style.clone(),
            None => self.master_style(context.master, &placeholder.kind),
        };
        text::overlay(&mut style, &base);
        let default = default_body(&placeholder.kind);
        let mut images = |id: &str| image_id(&self.images, context.part, context.rels, id);
        Proto {
            place: props
                .and_then(|p| p.child("a:xfrm"))
                .and_then(read_place)
                .or(upper.and_then(|u| u.place)),
            shape: props
                .and_then(preset)
                .or_else(|| upper.and_then(|u| u.shape.clone())),
            fill: props
                .and_then(|p| draw::fill(p, context.colors, &mut images))
                .or_else(|| upper.and_then(|u| u.fill.clone())),
            line: props
                .and_then(|p| p.child("a:ln"))
                .and_then(|l| draw::line(l, None, context.colors))
                .or_else(|| upper.and_then(|u| u.line.clone())),
            body: text::body(
                body.and_then(|b| b.child("a:bodyPr")),
                upper.map_or(&default, |u| &u.body),
            ),
            style,
            placeholder,
        }
    }

    fn master_style(&self, master: Option<usize>, kind: &str) -> TextStyle {
        let Some(master) = master.and_then(|m| self.masters.get(m)) else {
            return self.styles[0].clone();
        };
        match kind {
            "title" | "ctrTitle" => master.title.clone(),
            "dt" | "ftr" | "sldNum" | "hdr" => master.other.clone(),
            _ => master.body.clone(),
        }
    }

    fn theme(&mut self, part: &str) -> Result<usize> {
        if let Some(at) = self.themes.iter().position(|t| t.part == part) {
            return Ok(at);
        }
        let root = self.package.read_xml(part)?;
        let elements = root.child("a:themeElements");
        let font = |name: &str| {
            elements
                .and_then(|e| e.path(&["a:fontScheme", name, "a:latin"]))
                .and_then(|l| l.attr("typeface"))
                .filter(|f| !f.is_empty())
                .unwrap_or("Calibri")
                .to_owned()
        };
        let mut colors: BTreeMap<String, String> = [
            ("dk1", "#000000"),
            ("lt1", "#ffffff"),
            ("dk2", "#44546a"),
            ("lt2", "#e7e6e6"),
            ("accent1", "#4472c4"),
            ("accent2", "#ed7d31"),
            ("accent3", "#a5a5a5"),
            ("accent4", "#ffc000"),
            ("accent5", "#5b9bd5"),
            ("accent6", "#70ad47"),
            ("hlink", "#0563c1"),
            ("folHlink", "#954f72"),
        ]
        .into_iter()
        .map(|(n, c)| (n.to_owned(), c.to_owned()))
        .collect();
        for e in elements
            .and_then(|e| e.child("a:clrScheme"))
            .into_iter()
            .flat_map(Element::elements)
        {
            if let Some(color) = draw::color(e, &Colors::default()) {
                colors.insert(e.name.trim_start_matches("a:").to_owned(), color);
            }
        }
        let list = |name: &str| -> Vec<Element> {
            elements
                .and_then(|e| e.path(&["a:fmtScheme", name]))
                .into_iter()
                .flat_map(Element::elements)
                .cloned()
                .collect()
        };
        self.formats.push(Formats {
            fills: list("a:fillStyleLst"),
            lines: list("a:lnStyleLst"),
            backgrounds: list("a:bgFillStyleLst"),
        });
        self.themes.push(Theme {
            part: part.into(),
            name: root.attr("name").unwrap_or("Theme").into(),
            colors,
            major: font("a:majorFont"),
            minor: font("a:minorFont"),
        });
        Ok(self.themes.len() - 1)
    }

    /// The slides in order, each with a key for the interface.
    pub fn slide_parts(&mut self) -> Result<Vec<(String, String)>> {
        self.load_layouts()?;
        let list = self.presentation.child("p:sldIdLst");
        Ok(list
            .into_iter()
            .flat_map(Element::elements)
            .filter_map(|s| {
                let rel = self.rels.get(s.attr("r:id")?)?;
                Some((
                    format!("s{}", s.attr("id")?),
                    resolve(&self.main, &rel.target),
                ))
            })
            .collect())
    }

    pub fn slide(&mut self, key: String, part: &str) -> Result<Slide> {
        let root = self.package.read_xml(part)?;
        let rels = self.package.relationships(part)?;
        self.slide_from(key, part, &root, &rels)
    }

    pub fn slide_from(
        &mut self,
        key: String,
        part: &str,
        root: &Element,
        rels: &Relationships,
    ) -> Result<Slide> {
        let layout_part = rels
            .of_kind("slideLayout")
            .map(|r| resolve(part, &r.target))
            .ok_or_else(|| Error::malformed("a slide has no layout"))?;
        let layout = self
            .layouts
            .iter()
            .position(|l| l.part.eq_ignore_ascii_case(&layout_part))
            .ok_or_else(|| Error::malformed("a slide uses a missing layout"))?;
        let info = &self.infos[layout];
        let colors = override_colors(root, &info.colors);
        let protos = info.protos.clone();
        let context = Context {
            part,
            rels,
            colors: &colors,
            theme: self.layouts[layout].theme,
            protos: &protos,
            master: Some(info.master),
        };
        let background = self.background(root, &context);
        let mut objects = Vec::new();
        for (index, e) in shapes(root).enumerate() {
            if let Some(object) = self.object(e, index, &context, 0)? {
                objects.push(object);
            }
        }
        unique_ids(&mut objects);
        Ok(Slide {
            key,
            part: Some(part.into()),
            layout,
            background,
            hidden: !shown(root, "show"),
            fixed: shown(root, "showMasterSp"),
            objects,
        })
    }

    /// Reads one object as it would look on a slide with another layout.
    pub fn object_on(
        &mut self,
        layout: usize,
        e: &Element,
        index: usize,
        part: &str,
        rels: &Relationships,
    ) -> Result<Option<Object>> {
        let info = &self.infos[layout];
        let (colors, protos, master) = (info.colors.clone(), info.protos.clone(), info.master);
        let context = Context {
            part,
            rels,
            colors: &colors,
            theme: self.layouts[layout].theme,
            protos: &protos,
            master: Some(master),
        };
        self.object(e, index, &context, 0)
    }

    /// What colour names mean on a slide.
    pub fn colors(&self, layout: usize, root: &Element) -> Colors {
        override_colors(root, &self.infos[layout].colors)
    }

    fn background(&self, root: &Element, context: &Context<'_>) -> Option<Fill> {
        let bg = root.path(&["p:cSld", "p:bg"])?;
        let mut images = |id: &str| image_id(&self.images, context.part, context.rels, id);
        if let Some(props) = bg.child("p:bgPr") {
            return draw::fill(props, context.colors, &mut images);
        }
        let reference = bg.child("p:bgRef")?;
        self.format_fill(reference, context)
    }

    /// The fill a theme defines under a number, in the colour of the reference.
    fn format_fill(&self, reference: &Element, context: &Context<'_>) -> Option<Fill> {
        let index = reference.attr_f64("idx")? as usize;
        let formats = &self.formats[context.theme];
        let e = match index {
            0 | 1000 => return Some(Fill::None),
            1..1000 => formats.fills.get(index - 1),
            _ => formats.backgrounds.get(index - 1001),
        };
        let colors = Colors {
            base: draw::color(reference, context.colors),
            map: context.colors.map.clone(),
        };
        // Pictures in themes belong to the theme's own relationships and are rare.
        e.and_then(|e| draw::one_fill(e, &colors, &mut |_| None))
            .or_else(|| colors.base.map(|color| Fill::Solid { color }))
    }

    fn style_index(&mut self, style: TextStyle) -> usize {
        match self.styles.iter().position(|s| *s == style) {
            Some(at) => at,
            None => {
                self.styles.push(style);
                self.styles.len() - 1
            }
        }
    }

    fn object(
        &mut self,
        e: &Element,
        index: usize,
        context: &Context<'_>,
        nesting: usize,
    ) -> Result<Option<Object>> {
        if nesting > MAX_NESTING {
            return Ok(None);
        }
        let mut object = match e.name.as_str() {
            "p:sp" | "p:cxnSp" => self.shape(e, context),
            "p:pic" => self.picture(e, context),
            "p:grpSp" => self.group(e, context, nesting)?,
            "p:graphicFrame" => self.frame(e, context, nesting)?,
            "mc:AlternateContent" => {
                // The fallback is what a program that does not know the content shows.
                let options = ["mc:Fallback", "mc:Choice"];
                let inner = options
                    .iter()
                    .filter_map(|n| e.child(n))
                    .flat_map(Element::elements)
                    .find(|c| SHAPES.contains(&c.name.as_str()));
                let Some(inner) = inner else { return Ok(None) };
                let Some(mut inner) = self.object(inner, index, context, nesting + 1)? else {
                    return Ok(None);
                };
                if inner.kind != Kind::Opaque {
                    let child = Object {
                        x: 0.0,
                        y: 0.0,
                        rotation: 0.0,
                        ..inner.clone()
                    };
                    inner = Object {
                        kind: Kind::Opaque,
                        inner: Some([inner.w, inner.h]),
                        children: vec![child],
                        text: None,
                        fill: None,
                        line: None,
                        media: None,
                        ..inner
                    };
                }
                inner.label = Some("Object".into());
                inner.fixed_size = true;
                inner
            }
            _ => return Ok(None),
        };
        let props = [
            "p:nvSpPr",
            "p:nvPicPr",
            "p:nvGrpSpPr",
            "p:nvGraphicFramePr",
            "p:nvCxnSpPr",
        ]
        .iter()
        .find_map(|n| e.child(n))
        .and_then(|n| n.child("p:cNvPr"));
        if let Some(props) = props {
            if props.attr("hidden") == Some("1") && nesting > 0 {
                return Ok(None);
            }
            object.id = props.attr_f64("id").map_or(0, |v| v as u32);
            object.name = props.attr("name").unwrap_or("").into();
            object.alt = props.attr("descr").unwrap_or("").into();
        }
        object.from = Some(Origin {
            part: context.part.into(),
            index,
        });
        Ok(Some(object))
    }

    fn shape(&mut self, e: &Element, context: &Context<'_>) -> Object {
        let placeholder = placeholder(e);
        let proto = placeholder
            .as_ref()
            .and_then(|p| find_proto(context.protos, p))
            .cloned();
        let props = e.child("p:spPr");
        let place = props
            .and_then(|p| p.child("a:xfrm"))
            .and_then(read_place)
            .or(proto.as_ref().and_then(|p| p.place))
            .unwrap_or_default();
        let look = e.child("p:style");
        let mut images = |id: &str| image_id(&self.images, context.part, context.rels, id);
        let fill = props
            .and_then(|p| draw::fill(p, context.colors, &mut images))
            .or_else(|| proto.as_ref().and_then(|p| p.fill.clone()))
            .or_else(|| {
                look.and_then(|l| l.child("a:fillRef"))
                    .and_then(|r| self.format_fill(r, context))
            })
            .filter(|f| *f != Fill::None);
        let line = self.outline(
            props,
            look,
            proto.as_ref().and_then(|p| p.line.clone()),
            context,
        );
        let (shape, adjust) = props
            .and_then(preset)
            .or_else(|| proto.as_ref().and_then(|p| p.shape.clone()))
            .unwrap_or_else(|| ("rect".into(), Vec::new()));
        let kind = placeholder.as_ref().map_or("", |p| p.kind.as_str());
        let body = e.child("p:txBody");
        let mut style = body
            .and_then(|b| b.child("a:lstStyle"))
            .map_or_else(TextStyle::default, |l| text::levels(l, context.colors));
        // Text in a shape with a style takes the colour and font of that style.
        if let Some(reference) = look.and_then(|l| l.child("a:fontRef")) {
            let run = crate::model::RunProps {
                color: draw::color(reference, context.colors),
                font: match reference.attr("idx") {
                    Some("major") => Some("+mj-lt".into()),
                    Some("minor") => Some("+mn-lt".into()),
                    _ => None,
                },
                ..Default::default()
            };
            style.0.resize_with(9, Default::default);
            for level in &mut style.0 {
                level.run.or(&run);
            }
        }
        let base = match (&proto, &placeholder) {
            (Some(proto), _) => proto.style.clone(),
            (None, Some(_)) => self.master_style(context.master, kind),
            (None, None) => self.styles[0].clone(),
        };
        text::overlay(&mut style, &base);
        let style = self.style_index(style);
        let default = default_body(kind);
        let mut text = text::body(
            body.and_then(|b| b.child("a:bodyPr")),
            proto.as_ref().map_or(&default, |p| &p.body),
        );
        if let Some(body) = body {
            text.paragraphs = text::paragraphs(body, context.colors, context.rels);
        }
        let connector = e.name == "p:cxnSp";
        Object {
            kind: Kind::Shape,
            path: props
                .and_then(|p| p.child("a:custGeom"))
                .and_then(draw::custom_path),
            shape,
            adjust,
            fill,
            line,
            text: (!connector).then_some(text),
            style,
            placeholder,
            ..place.object()
        }
    }

    fn outline(
        &self,
        props: Option<&Element>,
        look: Option<&Element>,
        inherited: Option<Option<Line>>,
        context: &Context<'_>,
    ) -> Option<Line> {
        let themed = look.and_then(|l| l.child("a:lnRef")).and_then(|r| {
            let index = r.attr_f64("idx")? as usize;
            let colors = Colors {
                base: draw::color(r, context.colors),
                map: context.colors.map.clone(),
            };
            let e = self.formats[context.theme]
                .lines
                .get(index.checked_sub(1)?)?;
            draw::line(e, None, &colors).flatten()
        });
        let base = inherited.unwrap_or(themed);
        match props.and_then(|p| p.child("a:ln")) {
            Some(e) => match draw::line(e, base.as_ref(), context.colors) {
                Some(line) => line,
                None => base,
            },
            None => base,
        }
    }

    fn picture(&mut self, e: &Element, context: &Context<'_>) -> Object {
        let shape = self.shape(e, context);
        let blip = e.child("p:blipFill");
        let media = blip
            .and_then(|b| b.child("a:blip"))
            .and_then(|b| b.attr("r:embed"))
            .and_then(|id| image_id(&self.images, context.part, context.rels, id));
        let crop = blip.and_then(|b| b.child("a:srcRect")).map(|r| {
            ["l", "t", "r", "b"].map(|side| {
                r.attr(side)
                    .and_then(|v| match v.strip_suffix('%') {
                        Some(p) => number(p).map(|p| p / 100.0),
                        None => number(v).map(|p| p / 100_000.0),
                    })
                    .unwrap_or(0.0)
            })
        });
        Object {
            kind: if media.is_some() {
                Kind::Image
            } else {
                Kind::Opaque
            },
            label: media.is_none().then(|| "Picture".into()),
            media,
            crop: crop
                .filter(|c| c.iter().any(|v| *v != 0.0) && c[0] + c[2] < 1.0 && c[1] + c[3] < 1.0),
            text: None,
            ..shape
        }
    }

    fn group(&mut self, e: &Element, context: &Context<'_>, nesting: usize) -> Result<Object> {
        let xfrm = e.path(&["p:grpSpPr", "a:xfrm"]);
        let place = xfrm.and_then(read_place).unwrap_or_default();
        let pair = |name: &str, x: &str, y: &str| {
            let e = xfrm.and_then(|x| x.child(name))?;
            Some((emu_to_pt(e.attr_f64(x)?), emu_to_pt(e.attr_f64(y)?)))
        };
        let origin = pair("a:chOff", "x", "y").unwrap_or((place.x, place.y));
        let size = pair("a:chExt", "cx", "cy")
            .filter(|s| s.0 > 0.0 && s.1 > 0.0)
            .unwrap_or((place.w.max(1.0), place.h.max(1.0)));
        let mut children = Vec::new();
        for child in e.elements().filter(|c| SHAPES.contains(&c.name.as_str())) {
            if let Some(mut child) = self.object(child, 0, context, nesting + 1)? {
                child.x = round2(child.x - origin.0);
                child.y = round2(child.y - origin.1);
                child.from = None;
                children.push(child);
            }
        }
        Ok(Object {
            kind: Kind::Opaque,
            label: Some("Group".into()),
            children,
            inner: Some([size.0, size.1]),
            ..place.object()
        })
    }

    fn frame(&mut self, e: &Element, context: &Context<'_>, nesting: usize) -> Result<Object> {
        let place = e.child("p:xfrm").and_then(read_place).unwrap_or_default();
        let data = e.path(&["a:graphic", "a:graphicData"]);
        let mut object = Object {
            kind: Kind::Opaque,
            inner: Some([place.w, place.h]),
            placeholder: placeholder(e),
            ..place.object()
        };
        let uri = data.and_then(|d| d.attr("uri")).unwrap_or("");
        let end = uri.rsplit('/').next().unwrap_or("");
        object.label = Some(
            match end {
                "table" => "Table",
                "chart" | "chartex" => "Chart",
                "diagram" => "SmartArt",
                "ole" => "Embedded object",
                _ => "Object",
            }
            .into(),
        );
        if let Some(table) = data.and_then(|d| d.child("a:tbl")) {
            object.fixed_size = true;
            let base = self.styles[0].clone();
            let (children, size) = table::draw(
                table,
                &self.tables,
                context.colors,
                context.rels,
                &base,
                &mut |s| {
                    self.styles.iter().position(|o| *o == s).unwrap_or_else(|| {
                        self.styles.push(s);
                        self.styles.len() - 1
                    })
                },
            );
            object.children = children;
            object.inner = Some(size);
            (object.w, object.h) = (size[0], size[1]);
        } else if let Some(picture) = data.and_then(|d| d.find("p:pic"))
            && let Some(mut child) = self.object(picture, 0, context, nesting + 1)?
        {
            (child.x, child.y, child.from) = (0.0, 0.0, None);
            object.children.push(child);
        }
        Ok(object)
    }
}

pub(crate) const SHAPES: [&str; 6] = [
    "p:sp",
    "p:cxnSp",
    "p:pic",
    "p:grpSp",
    "p:graphicFrame",
    "mc:AlternateContent",
];

/// The shapes directly on a slide, layout or master.
pub(crate) fn shapes(root: &Element) -> impl Iterator<Item = &Element> {
    root.path(&["p:cSld", "p:spTree"])
        .into_iter()
        .flat_map(Element::elements)
        .filter(|e| SHAPES.contains(&e.name.as_str()))
}

fn shown(root: &Element, name: &str) -> bool {
    !matches!(root.attr(name), Some("0" | "false"))
}

fn override_colors(root: &Element, base: &Colors) -> Colors {
    match root.path(&["p:clrMapOvr", "a:overrideClrMapping"]) {
        Some(map) => Colors {
            map: map.attrs.iter().cloned().collect(),
            base: None,
        },
        None => base.clone(),
    }
}

fn image_id(
    images: &HashMap<String, String>,
    part: &str,
    rels: &Relationships,
    id: &str,
) -> Option<String> {
    let rel = rels.get(id).filter(|r| !r.external)?;
    images
        .get(&resolve(part, &rel.target).to_ascii_lowercase())
        .cloned()
}

pub(crate) fn placeholder(e: &Element) -> Option<Placeholder> {
    let holder = ["p:nvSpPr", "p:nvPicPr", "p:nvGraphicFramePr"]
        .iter()
        .find_map(|n| e.child(n))?;
    let ph = holder.path(&["p:nvPr", "p:ph"])?;
    Some(Placeholder {
        kind: ph.attr("type").unwrap_or("obj").into(),
        idx: ph.attr_f64("idx").map_or(0, |v| v as u32),
    })
}

/// Placeholders match by number, or by what they are for.
fn find_proto<'p>(protos: &'p [Proto], wanted: &Placeholder) -> Option<&'p Proto> {
    let role = |kind: &str| match kind {
        "title" | "ctrTitle" => 1,
        "dt" => 2,
        "ftr" => 3,
        "sldNum" => 4,
        _ => 0,
    };
    let same_role = |p: &&Proto| role(&p.placeholder.kind) == role(&wanted.kind);
    if wanted.idx > 0
        && let Some(found) = protos
            .iter()
            .find(|p| p.placeholder.idx == wanted.idx && same_role(p))
    {
        return Some(found);
    }
    protos
        .iter()
        .find(|p| p.placeholder.kind == wanted.kind)
        .or_else(|| protos.iter().find(same_role))
}

fn read_place(e: &Element) -> Option<Place> {
    let (off, ext) = (e.child("a:off")?, e.child("a:ext")?);
    let flag = |name: &str| matches!(e.attr(name), Some("1" | "true"));
    Some(Place {
        x: emu_to_pt(off.attr_f64("x")?),
        y: emu_to_pt(off.attr_f64("y")?),
        w: emu_to_pt(ext.attr_f64("cx")?.max(0.0)),
        h: emu_to_pt(ext.attr_f64("cy")?.max(0.0)),
        rotation: round2((e.attr_f64("rot").unwrap_or(0.0) / 60_000.0).rem_euclid(360.0)),
        flip_h: flag("flipH"),
        flip_v: flag("flipV"),
    })
}

impl Place {
    fn object(self) -> Object {
        Object {
            x: self.x,
            y: self.y,
            w: self.w,
            h: self.h,
            rotation: self.rotation,
            flip_h: self.flip_h,
            flip_v: self.flip_v,
            shape: "rect".into(),
            ..Object::default()
        }
    }
}

fn preset(props: &Element) -> Option<(String, Vec<f64>)> {
    if props.child("a:custGeom").is_some() {
        return Some(("custom".into(), Vec::new()));
    }
    let e = props.child("a:prstGeom")?;
    let adjust = e
        .child("a:avLst")
        .into_iter()
        .flat_map(Element::elements)
        .filter_map(|g| number(g.attr("fmla")?.strip_prefix("val ")?))
        .collect();
    Some((e.attr("prst")?.to_owned(), adjust))
}

fn default_body(kind: &str) -> TextBody {
    TextBody {
        anchor: match kind {
            "ctrTitle" => Anchor::Bottom,
            _ => Anchor::Top,
        },
        ..TextBody::default()
    }
}

/// What applies when a file leaves something out.
fn fallback() -> TextStyle {
    use crate::model::{Align, Bullet, Level, ParaProps, RunProps, Spacing};
    let level = Level {
        para: ParaProps {
            align: Some(Align::Left),
            margin: Some(0.0),
            indent: Some(0.0),
            line: Some(Spacing::Lines(1.0)),
            before: Some(Spacing::Points(0.0)),
            after: Some(Spacing::Points(0.0)),
            bullet: Some(Bullet::None),
            bullet_size: Some(1.0),
            ..ParaProps::default()
        },
        run: RunProps {
            size: Some(18.0),
            bold: Some(false),
            italic: Some(false),
            underline: Some(false),
            strike: Some(false),
            caps: Some(false),
            color: Some("dk1".into()),
            font: Some("+mn-lt".into()),
            shift: Some(0.0),
            tracking: Some(0.0),
        },
    };
    TextStyle(vec![level; 9])
}

/// The interface needs every object of a slide to have a number of its own.
fn unique_ids(objects: &mut [Object]) {
    let mut seen = std::collections::HashSet::new();
    let mut next = objects.iter().map(|o| o.id).max().unwrap_or(1).max(1);
    for object in objects {
        if object.id == 0 || !seen.insert(object.id) {
            next = next.saturating_add(1);
            object.id = next;
            seen.insert(next);
        }
    }
}
