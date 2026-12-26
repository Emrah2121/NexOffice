//! The model to PPTX, by patching the package the presentation came from.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;

use nex_core::opc::{Changes, ContentTypes, Relationships, absolute, rels_name, resolve};
use nex_core::units::pt_to_emu;
use nex_core::xml::{DECLARATION, Element, Node};
use nex_core::{Error, MediaStore, Package, Result};

use crate::draw::{self, Colors, put};
use crate::model::{Deck, Fill, Kind, Object, Placeholder, Slide, Theme};
use crate::read::{Reader, SHAPES, shapes};
use crate::{template, text};

const SLIDE_TYPE: &str = "application/vnd.openxmlformats-officedocument.presentationml.slide+xml";
const A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const P: &str = "http://schemas.openxmlformats.org/presentationml/2006/main";
const R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

const PROPS_ORDER: [&str; 15] = [
    "a:xfrm",
    "a:custGeom",
    "a:prstGeom",
    "a:noFill",
    "a:solidFill",
    "a:gradFill",
    "a:blipFill",
    "a:pattFill",
    "a:grpFill",
    "a:ln",
    "a:effectLst",
    "a:effectDag",
    "a:scene3d",
    "a:sp3d",
    "a:extLst",
];

/// A slide as it is in the package.
struct Loaded {
    root: Element,
    rels: Relationships,
    slide: Slide,
}

struct Writer<'a> {
    package: &'a Package,
    media: &'a MediaStore,
    reader: Reader<'a>,
    loaded: HashMap<String, Rc<Loaded>>,
    changes: Changes,
    types: ContentTypes,
    warnings: Vec<String>,
}

pub fn write_pptx(
    deck: &Deck,
    package: Option<&Package>,
    media: &MediaStore,
) -> Result<(Vec<u8>, Vec<String>)> {
    let own;
    let package = match package {
        Some(package) => package,
        None => {
            own = template::package()?;
            &own
        }
    };
    let mut reader = Reader::new(package)?;
    reader.known_images(media);
    let originals = reader.slide_parts()?;
    let mut writer = Writer {
        types: package.content_types()?,
        package,
        media,
        reader,
        loaded: HashMap::new(),
        changes: Changes::new(),
        warnings: Vec::new(),
    };
    for theme in &deck.themes {
        writer.theme(theme)?;
    }
    writer.slides(deck, &originals)?;
    let Writer {
        mut changes,
        mut types,
        warnings,
        ..
    } = writer;
    if changes.is_empty() {
        return Ok((package.save(changes)?, warnings));
    }
    package.prune(&mut changes, &mut types)?;
    changes.insert(
        "[Content_Types].xml".into(),
        Some(types.to_xml().into_bytes()),
    );
    Ok((package.save(changes)?, warnings))
}

impl Writer<'_> {
    fn theme(&mut self, theme: &Theme) -> Result<()> {
        let Some(old) = self.reader.themes.iter().find(|t| t.part == theme.part) else {
            return Ok(());
        };
        if old == theme {
            return Ok(());
        }
        let mut root = self.package.read_xml(&theme.part)?;
        root.set_attr("name", &theme.name);
        let Some(elements) = root.child_mut("a:themeElements") else {
            return Ok(());
        };
        if let Some(scheme) = elements.child_mut("a:clrScheme") {
            scheme.set_attr("name", &theme.name);
            for (name, color) in &theme.colors {
                if old.colors.get(name) != Some(color)
                    && color.starts_with('#')
                    && let Some(e) = scheme.child_mut(&format!("a:{name}"))
                {
                    e.children = vec![Node::Element(draw::color_element(color))];
                }
            }
        }
        for (name, old, new) in [
            ("a:majorFont", &old.major, &theme.major),
            ("a:minorFont", &old.minor, &theme.minor),
        ] {
            if old != new
                && let Some(latin) = elements
                    .child_mut("a:fontScheme")
                    .and_then(|f| f.child_mut(name))
                    .and_then(|f| f.child_mut("a:latin"))
            {
                latin.attrs.retain(|(n, _)| n == "typeface");
                latin.set_attr("typeface", new);
            }
        }
        self.store(&theme.part, &root);
        Ok(())
    }

    fn store(&mut self, part: &str, root: &Element) {
        let xml = format!("{DECLARATION}{}", root.to_xml());
        self.changes.insert(part.to_owned(), Some(xml.into_bytes()));
    }

    fn load(&mut self, part: &str) -> Result<Rc<Loaded>> {
        if let Some(loaded) = self.loaded.get(part) {
            return Ok(Rc::clone(loaded));
        }
        let root = self.package.read_xml(part)?;
        let rels = self.package.relationships(part)?;
        let slide = self.reader.slide_from(String::new(), part, &root, &rels)?;
        let loaded = Rc::new(Loaded { root, rels, slide });
        self.loaded.insert(part.into(), Rc::clone(&loaded));
        Ok(loaded)
    }

    fn slides(&mut self, deck: &Deck, originals: &[(String, String)]) -> Result<()> {
        let part_of: BTreeMap<&str, &str> = originals
            .iter()
            .map(|(key, part)| (key.as_str(), part.as_str()))
            .collect();
        // Originals keep their part. Everything else gets a new one.
        let mut targets = Vec::new();
        let mut kept = HashSet::new();
        let mut number = 1;
        for slide in &deck.slides {
            if slide.layout >= self.reader.layouts.len() {
                return Err(Error::invalid("A slide uses a layout that does not exist."));
            }
            let own = part_of
                .get(slide.key.as_str())
                .filter(|p| slide.part.as_deref() == Some(**p));
            if let Some(part) = own.filter(|p| kept.insert(**p)) {
                targets.push(((*part).to_owned(), true));
                continue;
            }
            let part = loop {
                let name = format!("ppt/slides/slide{number}.xml");
                number += 1;
                if !self.package.contains(&name) {
                    break name;
                }
            };
            targets.push((part, false));
        }
        let removed: HashSet<String> = originals
            .iter()
            .map(|(_, part)| part)
            .filter(|p| !kept.contains(p.as_str()))
            .map(|p| p.to_ascii_lowercase())
            .collect();
        for (index, (slide, (part, original))) in deck.slides.iter().zip(&targets).enumerate() {
            self.slide(slide, part, *original, &removed, index + 1)?;
        }
        self.list(originals, &targets)
    }

    /// Writes one slide, unless it is still as in the package.
    fn slide(
        &mut self,
        slide: &Slide,
        target: &str,
        original: bool,
        removed: &HashSet<String>,
        number: usize,
    ) -> Result<()> {
        let source = slide
            .part
            .as_ref()
            .filter(|p| self.package.contains(p))
            .cloned();
        let base = source.as_deref().map(|p| self.load(p)).transpose()?;
        let dead: Vec<String> = base
            .iter()
            .flat_map(|b| &b.rels.items)
            .filter(|r| {
                !r.external
                    && r.kind.ends_with("/slide")
                    && removed.contains(&resolve(target, &r.target).to_ascii_lowercase())
            })
            .map(|r| r.id.clone())
            .collect();
        if original && dead.is_empty() && base.as_ref().is_some_and(|b| same_slide(&b.slide, slide))
        {
            return Ok(());
        }
        let mut root = base.as_ref().map_or_else(new_slide, |b| b.root.clone());
        let mut rels = base
            .as_ref()
            .map_or_else(Relationships::default, |b| b.rels.clone());
        rels.items.retain(|r| !dead.contains(&r.id));
        if !original {
            // Notes and comments belong to one slide only.
            rels.items.retain(|r| {
                !["notesSlide", "comments", "slideUpdateInfo"]
                    .contains(&r.kind.rsplit('/').next().unwrap_or(""))
            });
        }
        let layout = absolute(&self.reader.layouts[slide.layout].part);
        match rels
            .items
            .iter_mut()
            .find(|r| r.kind.ends_with("/slideLayout"))
        {
            Some(rel) => {
                if resolve(target, &rel.target) != resolve(target, &layout) {
                    rel.target = layout;
                }
            }
            None => {
                rels.ensure("slideLayout", &layout, false);
            }
        }
        flag(&mut root, "show", !slide.hidden);
        flag(&mut root, "showMasterSp", slide.fixed);
        let colors = self.reader.colors(slide.layout, &root);
        if base.as_ref().and_then(|b| b.slide.background.as_ref()) != slide.background.as_ref() {
            self.background(&mut root, slide.background.as_ref(), &mut rels);
        }
        let mut elements = Vec::new();
        for object in &slide.objects {
            let element = self.object(
                object,
                slide,
                source.as_deref(),
                &colors,
                &mut root,
                &mut rels,
            )?;
            elements.extend(element.map(Node::Element));
        }
        for element in &mut elements {
            if let Node::Element(e) = element {
                drop_links(e, &dead);
            }
        }
        let tree = root
            .child_mut("p:cSld")
            .and_then(|c| c.child_mut("p:spTree"))
            .ok_or_else(|| Error::malformed("a slide has no shapes list"))?;
        tree.children
            .retain(|n| !matches!(n, Node::Element(e) if SHAPES.contains(&e.name.as_str())));
        let at = tree
            .children
            .iter()
            .position(|n| matches!(n, Node::Element(e) if e.name == "p:extLst"))
            .unwrap_or(tree.children.len());
        tree.children.splice(at..at, elements);
        self.animations(&mut root, slide, number);
        self.store(target, &root);
        self.changes
            .insert(rels_name(target), Some(rels.to_xml().into_bytes()));
        if !original {
            self.types.set_override(target, SLIDE_TYPE);
        }
        Ok(())
    }

    /// Animations of an object that is gone would make the file faulty.
    fn animations(&mut self, root: &mut Element, slide: &Slide, number: usize) {
        fn collect(e: &Element, out: &mut Vec<String>) {
            if let Some(id) = e.attr("spid") {
                out.push(id.into());
            }
            for child in e.elements() {
                collect(child, out);
            }
        }
        let Some(timing) = root.child("p:timing") else {
            return;
        };
        let mut used = Vec::new();
        collect(timing, &mut used);
        let ids: HashSet<String> = slide.objects.iter().map(|o| o.id.to_string()).collect();
        // Parts of groups can be animated too. Groups are written back whole.
        let grouped = |id: &str| {
            root.path(&["p:cSld", "p:spTree"])
                .is_some_and(|t| has_id(t, id))
        };
        if used.iter().any(|id| !ids.contains(id) && !grouped(id)) {
            root.children
                .retain(|n| !matches!(n, Node::Element(e) if e.name == "p:timing"));
            self.warnings.push(format!(
                "The animations of slide {number} were removed, because an animated object was deleted."
            ));
        }
    }

    fn embed(&mut self, id: &str, rels: &mut Relationships) -> Option<String> {
        let media = self.media.get(id)?;
        let target = match &media.part {
            Some(part) if self.package.contains(part) => part.clone(),
            _ => {
                let name = format!("ppt/media/nex_{id}.{}", media.extension);
                self.types.ensure_default(media.extension, media.mime);
                self.changes
                    .insert(name.clone(), Some(media.bytes.to_vec()));
                name
            }
        };
        Some(rels.ensure("image", &absolute(&target), false))
    }

    fn background(&mut self, root: &mut Element, fill: Option<&Fill>, rels: &mut Relationships) {
        let element = fill.map(|f| {
            let fill = draw::fill_element(f, &mut |id| self.embed(id, rels));
            Element::new("p:bg").push(
                Element::new("p:bgPr")
                    .push(fill)
                    .push(Element::new("a:effectLst")),
            )
        });
        if let Some(data) = root.child_mut("p:cSld") {
            put(data, &["p:bg"], element, &["p:bg", "p:spTree"]);
        }
    }

    fn object(
        &mut self,
        object: &Object,
        slide: &Slide,
        source: Option<&str>,
        colors: &Colors,
        root: &mut Element,
        rels: &mut Relationships,
    ) -> Result<Option<Element>> {
        if let Some(from) = object
            .from
            .as_ref()
            .filter(|f| self.package.contains(&f.part))
        {
            let origin = self.load(&from.part)?;
            let element = shapes(&origin.root).nth(from.index);
            let base = origin
                .slide
                .objects
                .iter()
                .find(|o| o.from.as_ref() == Some(from));
            if let (Some(element), Some(base)) = (element, base) {
                let mut element = element.clone();
                let mut base = base.clone();
                if origin.slide.layout != slide.layout || base.placeholder != object.placeholder {
                    // What the object inherits has changed, so it is compared with that.
                    set_placeholder(&mut element, object.placeholder.as_ref());
                    if let Some(read) = self.reader.object_on(
                        slide.layout,
                        &element,
                        from.index,
                        &from.part,
                        &origin.rels,
                    )? {
                        base = read;
                    }
                }
                if source != Some(from.part.as_str()) {
                    adopt(&mut element, &origin, &from.part, root, rels);
                }
                self.patch(&mut element, object, Some(&base), colors, rels);
                return Ok(Some(element));
            }
        }
        if object.kind == Kind::Opaque {
            // Its content is only in the original file.
            return Ok(None);
        }
        let mut element = new_shape(object);
        let base = object.placeholder.as_ref().and_then(|wanted| {
            self.reader.layouts[slide.layout]
                .placeholders
                .iter()
                .find(|p| p.placeholder.as_ref() == Some(wanted))
                .cloned()
        });
        let base = base.filter(|b| (b.kind == Kind::Image) == (object.kind == Kind::Image));
        self.patch(&mut element, object, base.as_ref(), colors, rels);
        Ok(Some(element))
    }

    /// Makes an element say what the object says. Without `base`, everything is written.
    fn patch(
        &mut self,
        e: &mut Element,
        object: &Object,
        base: Option<&Object>,
        colors: &Colors,
        rels: &mut Relationships,
    ) {
        if e.name == "mc:AlternateContent" {
            for branch in &mut e.children {
                let Node::Element(branch) = branch else {
                    continue;
                };
                for inner in &mut branch.children {
                    if let Node::Element(inner) = inner
                        && SHAPES.contains(&inner.name.as_str())
                    {
                        place(inner, object, base);
                        identify(inner, object, base);
                    }
                }
            }
            return;
        }
        identify(e, object, base);
        place(e, object, base);
        if object.kind == Kind::Opaque {
            return;
        }
        let differs = |test: fn(&Object, &Object) -> bool| base.is_none_or(|b| test(b, object));
        if let Some(props) = e.child_mut("p:spPr") {
            let shape_changed =
                differs(|a, b| (&a.shape, &a.adjust, &a.path) != (&b.shape, &b.adjust, &b.path));
            if shape_changed && object.shape != "custom" {
                let mut list = Element::new("a:avLst");
                let names: &[&str] = if object.adjust.len() == 1 {
                    &["adj"]
                } else {
                    &[
                        "adj1", "adj2", "adj3", "adj4", "adj5", "adj6", "adj7", "adj8",
                    ]
                };
                for (name, value) in names.iter().zip(&object.adjust) {
                    list = list.push(
                        Element::new("a:gd")
                            .with("name", name)
                            .with("fmla", format!("val {}", value.round())),
                    );
                }
                let shape = Element::new("a:prstGeom")
                    .with("prst", &object.shape)
                    .push(list);
                put(
                    props,
                    &["a:prstGeom", "a:custGeom"],
                    Some(shape),
                    &PROPS_ORDER,
                );
            }
            if differs(|a, b| a.fill != b.fill) && object.kind == Kind::Shape {
                let fill = object.fill.as_ref().unwrap_or(&Fill::None);
                let fill = draw::fill_element(fill, &mut |id| self.embed(id, rels));
                put(props, &draw::FILLS, Some(fill), &PROPS_ORDER);
            }
            if differs(|a, b| a.line != b.line) && !(base.is_none() && object.line.is_none()) {
                let line = draw::write_line(props.child("a:ln"), object.line.as_ref());
                put(props, &["a:ln"], Some(line), &PROPS_ORDER);
            }
        }
        if object.kind == Kind::Image
            && let Some(blip) = e.child_mut("p:blipFill")
        {
            if differs(|a, b| a.media != b.media)
                && let Some(id) = object.media.as_ref().and_then(|m| self.embed(m, rels))
            {
                let order = ["a:blip", "a:srcRect", "a:tile", "a:stretch"];
                let new = Element::new("a:blip").with("r:embed", id);
                put(blip, &["a:blip"], Some(new), &order);
            }
            if differs(|a, b| a.crop != b.crop) {
                let crop = object.crop.map(|c| {
                    let mut e = Element::new("a:srcRect");
                    for (name, v) in ["l", "t", "r", "b"].iter().zip(c) {
                        if v != 0.0 {
                            e.set_attr(name, (v.clamp(-10.0, 1.0) * 100_000.0).round() as i64);
                        }
                    }
                    e
                });
                put(
                    blip,
                    &["a:srcRect"],
                    crop,
                    &["a:blip", "a:srcRect", "a:tile", "a:stretch"],
                );
            }
        }
        if let Some(body) = &object.text
            && e.name == "p:sp"
        {
            let base_text = base.and_then(|b| b.text.as_ref());
            let old = e.child("p:txBody");
            // An empty box without a text body does not need one.
            let empty = body.paragraphs.iter().all(|p| p.runs.is_empty());
            if base_text != Some(body) && !(old.is_none() && empty && object.placeholder.is_none())
            {
                let new = text::write_body(old, "p:txBody", body, base_text, colors, rels);
                let order = ["p:nvSpPr", "p:spPr", "p:style", "p:txBody", "p:extLst"];
                put(e, &["p:txBody"], Some(new), &order);
            }
        }
    }

    /// Updates the list of slides, and what else in the presentation refers to them.
    fn list(&mut self, originals: &[(String, String)], targets: &[(String, bool)]) -> Result<()> {
        let same = originals.len() == targets.len()
            && originals
                .iter()
                .zip(targets)
                .all(|((_, a), (b, original))| *original && a == b);
        if same {
            return Ok(());
        }
        let main = self.reader.main.clone();
        let mut root = self.reader.presentation.clone();
        let mut rels = self.reader.rels.clone();
        let entries: Vec<Element> = root
            .child("p:sldIdLst")
            .into_iter()
            .flat_map(Element::elements)
            .cloned()
            .collect();
        let entry_of = |part: &str| {
            entries.iter().find(|e| {
                e.attr("r:id")
                    .and_then(|id| self.reader.rels.get(id))
                    .is_some_and(|r| resolve(&main, &r.target) == part)
            })
        };
        let mut next = entries
            .iter()
            .filter_map(|e| e.attr("id")?.parse::<u32>().ok())
            .max()
            .unwrap_or(255)
            .max(255);
        let mut list = Element::new("p:sldIdLst");
        let mut ids = Vec::new();
        for (part, original) in targets {
            let entry = match entry_of(part).filter(|_| *original) {
                Some(entry) => entry.clone(),
                None => {
                    next += 1;
                    Element::new("p:sldId")
                        .with("id", next)
                        .with("r:id", rels.ensure("slide", &absolute(part), false))
                }
            };
            ids.push(entry.attr("id").unwrap_or_default().to_owned());
            list = list.push(entry);
        }
        let live: HashSet<String> = list
            .elements()
            .filter_map(|e| e.attr("r:id").map(str::to_owned))
            .collect();
        rels.items
            .retain(|r| !r.kind.ends_with("/slide") || live.contains(&r.id));
        put(
            &mut root,
            &["p:sldIdLst"],
            Some(list),
            &[
                "p:sldMasterIdLst",
                "p:notesMasterIdLst",
                "p:handoutMasterIdLst",
                "p:sldIdLst",
                "p:sldSz",
                "p:notesSz",
            ],
        );
        custom_shows(&mut root, &live);
        sections(&mut root, &ids);
        self.store(&main, &root);
        self.changes
            .insert(rels_name(&main), Some(rels.to_xml().into_bytes()));
        Ok(())
    }
}

fn same_slide(a: &Slide, b: &Slide) -> bool {
    a.layout == b.layout
        && a.background == b.background
        && a.hidden == b.hidden
        && a.fixed == b.fixed
        && a.objects == b.objects
}

fn has_id(e: &Element, id: &str) -> bool {
    (e.name == "p:cNvPr" && e.attr("id") == Some(id)) || e.elements().any(|c| has_id(c, id))
}

fn flag(root: &mut Element, name: &str, on: bool) {
    let is = !matches!(root.attr(name), Some("0" | "false"));
    if is != on {
        root.attrs.retain(|(n, _)| n != name);
        if !on {
            root.set_attr(name, 0);
        }
    }
}

fn drop_links(e: &mut Element, dead: &[String]) {
    if dead.is_empty() {
        return;
    }
    e.children.retain(|n| {
        !matches!(n, Node::Element(h)
            if (h.name == "a:hlinkClick" || h.name == "a:hlinkMouseOver" || h.name == "a:hlinkHover")
                && h.attr("r:id").is_some_and(|id| dead.iter().any(|d| d == id)))
    });
    for child in &mut e.children {
        if let Node::Element(child) = child {
            drop_links(child, dead);
        }
    }
}

/// Makes an element from another slide valid in this one.
fn adopt(
    e: &mut Element,
    origin: &Loaded,
    part: &str,
    root: &mut Element,
    rels: &mut Relationships,
) {
    for (name, value) in &origin.root.attrs {
        if name.starts_with("xmlns:") && root.attr(name).is_none() {
            root.set_attr(name, value);
        }
    }
    fn walk(e: &mut Element, origin: &Loaded, part: &str, rels: &mut Relationships) {
        for (name, value) in &mut e.attrs {
            if !name.starts_with("r:") {
                continue;
            }
            if let Some(rel) = origin.rels.get(value) {
                let target = if rel.external {
                    rel.target.clone()
                } else {
                    absolute(&resolve(part, &rel.target))
                };
                *value = rels.ensure_type(rel.kind.clone(), &target, rel.external);
            }
        }
        for child in &mut e.children {
            if let Node::Element(child) = child {
                walk(child, origin, part, rels);
            }
        }
    }
    walk(e, origin, part, rels);
}

fn identify(e: &mut Element, object: &Object, base: Option<&Object>) {
    for holder in [
        "p:nvSpPr",
        "p:nvPicPr",
        "p:nvGrpSpPr",
        "p:nvGraphicFramePr",
        "p:nvCxnSpPr",
    ] {
        if let Some(props) = e.child_mut(holder).and_then(|h| h.child_mut("p:cNvPr")) {
            if props.attr("id") != Some(object.id.to_string().as_str()) {
                props.set_attr("id", object.id);
            }
            if base.is_none_or(|b| b.name != object.name) {
                props.set_attr("name", &object.name);
            }
            if base.map_or("", |b| b.alt.as_str()) != object.alt {
                props.set_attr("descr", &object.alt);
            }
        }
    }
}

/// Writes position, size and turn if they differ.
fn place(e: &mut Element, object: &Object, base: Option<&Object>) {
    let key = |o: &Object| (o.x, o.y, o.w, o.h, o.rotation, o.flip_h, o.flip_v);
    if base.is_some_and(|b| key(b) == key(object)) {
        return;
    }
    let frame = e.name == "p:graphicFrame";
    let name = if frame { "p:xfrm" } else { "a:xfrm" };
    let holder = match e.name.as_str() {
        "p:graphicFrame" => Some(e),
        "p:grpSp" => e.child_mut("p:grpSpPr"),
        _ => e.child_mut("p:spPr"),
    };
    let Some(holder) = holder else { return };
    let mut xfrm = holder
        .child(name)
        .cloned()
        .unwrap_or_else(|| Element::new(name));
    xfrm.attrs
        .retain(|(n, _)| !["rot", "flipH", "flipV"].contains(&n.as_str()));
    let turn = object.rotation.rem_euclid(360.0);
    if turn != 0.0 {
        xfrm.set_attr("rot", (turn * 60_000.0).round() as i64);
    }
    if object.flip_h {
        xfrm.set_attr("flipH", 1);
    }
    if object.flip_v {
        xfrm.set_attr("flipV", 1);
    }
    let order = ["a:off", "a:ext", "a:chOff", "a:chExt"];
    let emu = |v: f64| pt_to_emu(v.clamp(-160_000.0, 160_000.0));
    let off = Element::new("a:off")
        .with("x", emu(object.x))
        .with("y", emu(object.y));
    // A size taken from a table's rows must not replace what the file says.
    let resized = base.is_none_or(|b| (b.w, b.h) != (object.w, object.h));
    if resized || xfrm.child("a:ext").is_none() {
        let ext = Element::new("a:ext")
            .with("cx", emu(object.w.max(0.0)))
            .with("cy", emu(object.h.max(0.0)));
        put(&mut xfrm, &["a:ext"], Some(ext), &order);
    }
    put(&mut xfrm, &["a:off"], Some(off), &order);
    if frame {
        let order = ["p:nvGraphicFramePr", "p:xfrm", "a:graphic", "p:extLst"];
        put(holder, &["p:xfrm"], Some(xfrm), &order);
    } else {
        put(holder, &["a:xfrm"], Some(xfrm), &PROPS_ORDER);
    }
}

fn new_slide() -> Element {
    Element::new("p:sld")
        .with("xmlns:a", A)
        .with("xmlns:r", R)
        .with("xmlns:p", P)
        .push(
            Element::new("p:cSld").push(
                Element::new("p:spTree")
                    .push(
                        Element::new("p:nvGrpSpPr")
                            .push(Element::new("p:cNvPr").with("id", 1).with("name", ""))
                            .push(Element::new("p:cNvGrpSpPr"))
                            .push(Element::new("p:nvPr")),
                    )
                    .push(Element::new("p:grpSpPr")),
            ),
        )
        .push(Element::new("p:clrMapOvr").push(Element::new("a:masterClrMapping")))
}

fn new_shape(object: &Object) -> Element {
    let ids = Element::new("p:cNvPr")
        .with("id", object.id)
        .with("name", "");
    let holder = object.placeholder.as_ref().map(placeholder_element);
    let mut own = Element::new("p:nvPr");
    own.children.extend(holder.map(Node::Element));
    let props = Element::new("p:spPr");
    if object.kind == Kind::Image {
        return Element::new("p:pic")
            .push(
                Element::new("p:nvPicPr")
                    .push(ids)
                    .push(
                        Element::new("p:cNvPicPr")
                            .push(Element::new("a:picLocks").with("noChangeAspect", 1)),
                    )
                    .push(own),
            )
            .push(
                Element::new("p:blipFill")
                    .push(Element::new("a:stretch").push(Element::new("a:fillRect"))),
            )
            .push(props);
    }
    if object.shape == "line" {
        return Element::new("p:cxnSp")
            .push(
                Element::new("p:nvCxnSpPr")
                    .push(ids)
                    .push(Element::new("p:cNvCxnSpPr"))
                    .push(own),
            )
            .push(props);
    }
    let mut kind = Element::new("p:cNvSpPr");
    if object.placeholder.is_some() {
        kind = kind.push(Element::new("a:spLocks").with("noGrp", 1));
    } else if object.fill.is_none() && object.line.is_none() && object.shape == "rect" {
        kind.set_attr("txBox", 1);
    }
    Element::new("p:sp")
        .push(Element::new("p:nvSpPr").push(ids).push(kind).push(own))
        .push(props)
}

fn placeholder_element(placeholder: &Placeholder) -> Element {
    let mut e = Element::new("p:ph");
    if placeholder.kind != "obj" {
        e.set_attr("type", &placeholder.kind);
    }
    if placeholder.idx > 0 {
        e.set_attr("idx", placeholder.idx);
    }
    e
}

fn set_placeholder(e: &mut Element, placeholder: Option<&Placeholder>) {
    for holder in ["p:nvSpPr", "p:nvPicPr", "p:nvGraphicFramePr"] {
        let Some(props) = e.child_mut(holder).and_then(|h| h.child_mut("p:nvPr")) else {
            continue;
        };
        props
            .children
            .retain(|n| !matches!(n, Node::Element(p) if p.name == "p:ph"));
        if let Some(placeholder) = placeholder {
            props
                .children
                .insert(0, Node::Element(placeholder_element(placeholder)));
        }
    }
}

fn custom_shows(root: &mut Element, live: &HashSet<String>) {
    let Some(shows) = root.child_mut("p:custShowLst") else {
        return;
    };
    for show in &mut shows.children {
        if let Node::Element(show) = show
            && let Some(list) = show.child_mut("p:sldLst")
        {
            list.children.retain(
                |n| matches!(n, Node::Element(s) if s.attr("r:id").is_some_and(|id| live.contains(id))),
            );
        }
    }
}

/// Sections list every slide in order. New slides join the section of the slide before them.
fn sections(root: &mut Element, ids: &[String]) {
    fn find<'e>(e: &'e mut Element, name: &str) -> Option<&'e mut Element> {
        if e.name.ends_with(name) {
            return Some(e);
        }
        e.children.iter_mut().find_map(|n| match n {
            Node::Element(c) => find(c, name),
            Node::Text(_) => None,
        })
    }
    let Some(list) = root
        .child_mut("p:extLst")
        .and_then(|e| find(e, ":sectionLst"))
    else {
        return;
    };
    let mut section_of: HashMap<String, usize> = HashMap::new();
    for (index, section) in list.elements().enumerate() {
        for entry in section.elements().flat_map(Element::elements) {
            if let Some(id) = entry.attr("id") {
                section_of.insert(id.into(), index);
            }
        }
    }
    let count = list.elements().count();
    if count == 0 {
        return;
    }
    let mut members: Vec<Vec<&String>> = vec![Vec::new(); count];
    let mut current = 0;
    for id in ids {
        current = section_of.get(id).copied().unwrap_or(0).max(current);
        members[current].push(id);
    }
    let mut index = 0;
    for section in &mut list.children {
        let Node::Element(section) = section else {
            continue;
        };
        let prefix = section.name.split(':').next().unwrap_or("p14").to_owned();
        if let Some(entries) = find(section, ":sldIdLst") {
            entries.children = members[index]
                .iter()
                .map(|id| Node::Element(Element::new(&format!("{prefix}:sldId")).with("id", id)))
                .collect();
        }
        index += 1;
    }
}
