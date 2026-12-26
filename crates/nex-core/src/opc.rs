//! Office packages (ZIP files), with limits against hostile archives.
//!
//! The original bytes stay compressed in memory. Saving copies every untouched entry
//! as it is, so content NexOffice does not understand survives byte for byte.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::xml::{self, Element, Node};
use crate::{Error, Result};

const MAX_ENTRIES: usize = 20_000;
const MAX_PART_SIZE: u64 = 512 * 1024 * 1024;
const MAX_TOTAL_SIZE: u64 = 1024 * 1024 * 1024;
const MAX_RATIO: u64 = 1000;
/// Small parts may compress very well without being an attack.
const RATIO_FLOOR: u64 = 10 * 1024 * 1024;

type Archive = ZipArchive<Cursor<Arc<[u8]>>>;

/// Replacement content by part name. `None` removes the part.
pub type Changes = BTreeMap<String, Option<Vec<u8>>>;

#[derive(Clone)]
pub struct Package {
    archive: Archive,
    /// Lower-case name to actual name; part names are case-insensitive.
    names: HashMap<String, String>,
}

impl std::fmt::Debug for Package {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Package")
            .field("parts", &self.names.len())
            .finish()
    }
}

fn zip_error(error: zip::result::ZipError) -> Error {
    Error::malformed(format!("the package cannot be read ({error})"))
}

fn is_safe_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with(['/', '\\'])
        && !name.contains([':', '\0'])
        && !name.split(['/', '\\']).any(|part| part == "..")
}

impl Package {
    pub fn open(bytes: impl Into<Arc<[u8]>>) -> Result<Self> {
        let mut archive = ZipArchive::new(Cursor::new(bytes.into())).map_err(zip_error)?;
        if archive.len() > MAX_ENTRIES {
            return Err(Error::TooLarge("the package has too many parts".into()));
        }
        let mut names = HashMap::with_capacity(archive.len());
        let mut total = 0u64;
        for index in 0..archive.len() {
            let entry = archive.by_index_raw(index).map_err(zip_error)?;
            if entry.is_dir() {
                continue;
            }
            let name = entry.name().map_err(zip_error)?.into_owned();
            if !is_safe_name(&name) {
                return Err(Error::malformed(format!("unsafe part name \"{name}\"")));
            }
            let size = entry.size();
            total = total.saturating_add(size);
            if size > MAX_PART_SIZE || total > MAX_TOTAL_SIZE {
                return Err(Error::TooLarge("the package expands beyond 1 GB".into()));
            }
            if size > RATIO_FLOOR && size / entry.compressed_size().max(1) > MAX_RATIO {
                return Err(Error::TooLarge(
                    "the package is suspiciously compressed".into(),
                ));
            }
            names.insert(name.replace('\\', "/").to_ascii_lowercase(), name);
        }
        Ok(Self { archive, names })
    }

    /// Builds a new package from parts.
    pub fn from_parts(parts: &[(&str, &[u8])]) -> Result<Self> {
        Self::open(Self::build(parts)?)
    }

    /// The bytes of a package with these parts, in this order.
    pub fn build(parts: &[(&str, &[u8])]) -> Result<Vec<u8>> {
        let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
        for (name, bytes) in parts {
            write_part(&mut writer, name, bytes)?;
        }
        Ok(writer.finish().map_err(zip_error)?.into_inner())
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.names.values().map(String::as_str)
    }

    pub fn contains(&self, name: &str) -> bool {
        self.names.contains_key(&name.to_ascii_lowercase())
    }

    pub fn read(&self, name: &str) -> Result<Vec<u8>> {
        let actual = self
            .names
            .get(&name.to_ascii_lowercase())
            .ok_or_else(|| Error::malformed(format!("the part \"{name}\" is missing")))?;
        // Cloning shares the bytes and the index; it only copies the cursor.
        let mut archive = self.archive.clone();
        let entry = archive.by_name(actual).map_err(zip_error)?;
        let declared = entry.size();
        let mut out = Vec::with_capacity(declared.min(64 * 1024 * 1024) as usize);
        entry
            .take(declared + 1)
            .read_to_end(&mut out)
            .map_err(|e| Error::malformed(format!("the part \"{name}\" cannot be read ({e})")))?;
        if out.len() as u64 > declared {
            return Err(Error::malformed(format!(
                "the part \"{name}\" is larger than declared"
            )));
        }
        Ok(out)
    }

    pub fn read_text(&self, name: &str) -> Result<String> {
        let bytes = self.read(name)?;
        if bytes.starts_with(&[0xFF, 0xFE]) || bytes.starts_with(&[0xFE, 0xFF]) {
            return Ok(crate::fsx::decode_text(&bytes));
        }
        let mut text = String::from_utf8(bytes)
            .map_err(|_| Error::malformed(format!("the part \"{name}\" is not valid text")))?;
        if text.starts_with('\u{feff}') {
            text.drain(..3);
        }
        Ok(text)
    }

    pub fn read_xml(&self, name: &str) -> Result<Element> {
        xml::parse(&self.read_text(name)?)
    }

    pub fn relationships(&self, part: &str) -> Result<Relationships> {
        let name = rels_name(part);
        if self.contains(&name) {
            Relationships::parse(&self.read_xml(&name)?)
        } else {
            Ok(Relationships::default())
        }
    }

    /// Finds the main part through the package relationships.
    pub fn main_part(&self) -> Result<String> {
        self.relationships("")?
            .items
            .iter()
            .find(|r| r.kind.ends_with("/officeDocument"))
            .map(|r| resolve("", &r.target))
            .ok_or_else(|| Error::malformed("the package has no main document"))
    }

    pub fn content_types(&self) -> Result<ContentTypes> {
        Ok(ContentTypes {
            root: self.read_xml("[Content_Types].xml")?,
        })
    }

    /// Turns a template (`.dotx`, `.xltx`, `.potx`) into an ordinary document package.
    pub fn from_template(self) -> Result<Self> {
        let types = self.read_text("[Content_Types].xml")?;
        let fixed = types
            .replace(
                "wordprocessingml.template.main+xml",
                "wordprocessingml.document.main+xml",
            )
            .replace(
                "spreadsheetml.template.main+xml",
                "spreadsheetml.sheet.main+xml",
            )
            .replace(
                "presentationml.template.main+xml",
                "presentationml.presentation.main+xml",
            );
        if fixed == types {
            return Ok(self);
        }
        let mut changes = Changes::new();
        changes.insert("[Content_Types].xml".into(), Some(fixed.into_bytes()));
        Self::open(self.save(changes)?)
    }

    /// Writes the package with `changes` applied. Other parts are copied without recompression.
    pub fn save(&self, mut changes: Changes) -> Result<Vec<u8>> {
        let mut archive = self.archive.clone();
        let mut writer = ZipWriter::new(Cursor::new(Vec::with_capacity(
            self.archive.offset() as usize + 64 * 1024,
        )));
        for index in 0..archive.len() {
            let entry = archive.by_index_raw(index).map_err(zip_error)?;
            if entry.is_dir() {
                continue;
            }
            let name = entry.name().map_err(zip_error)?.into_owned();
            let key = changes
                .keys()
                .find(|k| k.eq_ignore_ascii_case(&name))
                .cloned();
            match key.and_then(|k| changes.remove(&k)) {
                Some(Some(bytes)) => {
                    drop(entry);
                    write_part(&mut writer, &name, &bytes)?;
                }
                Some(None) => {}
                None => writer.raw_copy_file(entry).map_err(zip_error)?,
            }
        }
        for (name, bytes) in changes {
            if let Some(bytes) = bytes {
                write_part(&mut writer, &name, &bytes)?;
            }
        }
        Ok(writer.finish().map_err(zip_error)?.into_inner())
    }
}

fn write_part(writer: &mut ZipWriter<Cursor<Vec<u8>>>, name: &str, bytes: &[u8]) -> Result<()> {
    // Images are already compressed, and OpenDocument requires a stored mimetype.
    let stored = name == "mimetype"
        || [".png", ".jpg", ".jpeg", ".gif"]
            .iter()
            .any(|e| name.to_ascii_lowercase().ends_with(e));
    let method = if stored {
        CompressionMethod::Stored
    } else {
        CompressionMethod::Deflated
    };
    writer
        .start_file(
            name,
            SimpleFileOptions::default().compression_method(method),
        )
        .map_err(zip_error)?;
    writer
        .write_all(bytes)
        .map_err(|e| Error::invalid(format!("Building the file failed: {e}")))
}

impl Package {
    /// Structural faults that make strict programs refuse or repair a file: broken XML, parts
    /// without a content type, relationships to missing parts and references to unknown ids.
    pub fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        let types = match self.content_types() {
            Ok(types) => types,
            Err(error) => return vec![error.to_string()],
        };
        for part in types.root.elements().filter_map(|e| e.attr("PartName")) {
            if !self.contains(part.trim_start_matches('/')) {
                out.push(format!("content type for missing part {part}"));
            }
        }
        for name in self
            .names()
            .filter(|n| *n != "[Content_Types].xml" && !n.ends_with('/'))
        {
            if types.of(name).is_none() {
                out.push(format!("{name} has no content type"));
            }
            if name.ends_with(".rels") || !name.ends_with(".xml") {
                continue;
            }
            let root = match self.read_xml(name) {
                Ok(root) => root,
                Err(error) => {
                    out.push(format!("{name}: {error}"));
                    continue;
                }
            };
            let rels = match self.relationships(name) {
                Ok(rels) => rels,
                Err(error) => {
                    out.push(format!("{name}: {error}"));
                    continue;
                }
            };
            for rel in &rels.items {
                if !rel.external && !self.contains(&resolve(name, &rel.target)) {
                    out.push(format!(
                        "{name}: {} points to missing {}",
                        rel.id, rel.target
                    ));
                }
            }
            check_references(&root, name, &rels, &mut out);
        }
        out
    }
}

impl Package {
    /// Removes parts that could be reached through relationships before `changes` but not
    /// any more. Parts that nothing ever referred to stay.
    pub fn prune(&self, changes: &mut Changes, types: &mut ContentTypes) -> Result<()> {
        let before = reachable(&|name| match self.contains(name) {
            true => self.read_text(name).map(Some),
            false => Ok(None),
        })?;
        let after = reachable(&|name| match changes.get(name) {
            Some(Some(bytes)) => Ok(Some(String::from_utf8_lossy(bytes).into_owned())),
            Some(None) => Ok(None),
            None if self.contains(name) => self.read_text(name).map(Some),
            None => Ok(None),
        })?;
        for part in before.difference(&after) {
            types.remove(part);
            changes.insert(rels_name(part), None);
            changes.insert(part.clone(), None);
        }
        Ok(())
    }
}

/// Every part that relationships lead to, starting from the package itself.
fn reachable(read: &dyn Fn(&str) -> Result<Option<String>>) -> Result<BTreeSet<String>> {
    let mut found = BTreeSet::new();
    let mut open = vec![String::new()];
    while let Some(part) = open.pop() {
        let Some(text) = read(&rels_name(&part))? else {
            continue;
        };
        for rel in Relationships::parse(&xml::parse(&text)?)?.items {
            let target = resolve(&part, &rel.target);
            if !rel.external && found.insert(target.clone()) {
                open.push(target);
            }
        }
    }
    Ok(found)
}

fn check_references(element: &Element, part: &str, rels: &Relationships, out: &mut Vec<String>) {
    for (key, value) in &element.attrs {
        if matches!(key.as_str(), "r:id" | "r:embed" | "r:link" | "r:pict")
            && !value.is_empty()
            && rels.get(value).is_none()
        {
            out.push(format!("{part}: {} uses unknown {value}", element.name));
        }
    }
    for child in element.elements() {
        check_references(child, part, rels, out);
    }
}

pub fn rels_name(part: &str) -> String {
    match part.rsplit_once('/') {
        Some((folder, file)) => format!("{folder}/_rels/{file}.rels"),
        None => format!("_rels/{part}.rels"),
    }
}

/// Resolves a relationship target against the part that owns it.
pub fn resolve(part: &str, target: &str) -> String {
    let target = target.replace('\\', "/");
    let mut segments: Vec<&str> = if target.starts_with('/') {
        Vec::new()
    } else {
        let mut folder: Vec<&str> = part.split('/').collect();
        folder.pop();
        folder
    };
    for segment in target.split('/') {
        match segment {
            "" | "." => {}
            ".." => {
                segments.pop();
            }
            other => segments.push(other),
        }
    }
    segments.join("/")
}

/// The target that leads from `part` to `target_part`, as an absolute package path.
pub fn absolute(target_part: &str) -> String {
    format!("/{target_part}")
}

#[derive(Debug, Clone, PartialEq)]
pub struct Relationship {
    pub id: String,
    pub kind: String,
    pub target: String,
    pub external: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Relationships {
    pub items: Vec<Relationship>,
}

impl Relationships {
    fn parse(root: &Element) -> Result<Self> {
        let items = root
            .elements()
            .filter(|e| e.name == "Relationship")
            .filter_map(|e| {
                Some(Relationship {
                    id: e.attr("Id")?.to_owned(),
                    kind: e.attr("Type")?.to_owned(),
                    target: e.attr("Target")?.to_owned(),
                    external: e.attr("TargetMode") == Some("External"),
                })
            })
            .collect();
        Ok(Self { items })
    }

    pub fn get(&self, id: &str) -> Option<&Relationship> {
        self.items.iter().find(|r| r.id == id)
    }

    /// The first internal relationship whose type ends with `/suffix`.
    pub fn of_kind(&self, suffix: &str) -> Option<&Relationship> {
        self.items
            .iter()
            .find(|r| !r.external && r.kind.rsplit('/').next() == Some(suffix))
    }

    /// Returns the id of a matching relationship, adding one if needed.
    /// `kind` is the last segment of an officeDocument relationship type.
    pub fn ensure(&mut self, kind: &str, target: &str, external: bool) -> String {
        let kind =
            format!("http://schemas.openxmlformats.org/officeDocument/2006/relationships/{kind}");
        self.ensure_type(kind, target, external)
    }

    /// Like [`Self::ensure`], with the whole relationship type.
    pub fn ensure_type(&mut self, kind: String, target: &str, external: bool) -> String {
        if let Some(existing) = self
            .items
            .iter()
            .find(|r| r.kind == kind && r.target == target && r.external == external)
        {
            return existing.id.clone();
        }
        let mut number = self.items.len() + 1;
        while self.get(&format!("rId{number}")).is_some() {
            number += 1;
        }
        let id = format!("rId{number}");
        self.items.push(Relationship {
            id: id.clone(),
            kind,
            target: target.to_owned(),
            external,
        });
        id
    }

    pub fn to_xml(&self) -> String {
        let mut out = String::from(xml::DECLARATION);
        out.push_str(
            "<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">",
        );
        for item in &self.items {
            let mut e = Element::new("Relationship")
                .with("Id", &item.id)
                .with("Type", &item.kind)
                .with("Target", &item.target);
            if item.external {
                e.set_attr("TargetMode", "External");
            }
            e.write(&mut out);
        }
        out.push_str("</Relationships>");
        out
    }
}

#[derive(Debug, Clone)]
pub struct ContentTypes {
    root: Element,
}

impl ContentTypes {
    pub fn of(&self, part: &str) -> Option<&str> {
        let path = format!("/{part}");
        let extension = part.rsplit('.').next().unwrap_or_default();
        let find = |element: &str, key: &str, value: &str| {
            self.root
                .elements()
                .find(|e| {
                    e.name == element && e.attr(key).is_some_and(|v| v.eq_ignore_ascii_case(value))
                })
                .and_then(|e| e.attr("ContentType"))
        };
        find("Override", "PartName", &path).or_else(|| find("Default", "Extension", extension))
    }

    pub fn ensure_default(&mut self, extension: &str, content_type: &str) {
        let exists = self.root.elements().any(|e| {
            e.name == "Default"
                && e.attr("Extension")
                    .is_some_and(|v| v.eq_ignore_ascii_case(extension))
        });
        if !exists {
            self.root.children.insert(
                0,
                Node::Element(
                    Element::new("Default")
                        .with("Extension", extension)
                        .with("ContentType", content_type),
                ),
            );
        }
    }

    pub fn set_override(&mut self, part: &str, content_type: &str) {
        self.remove(part);
        self.root.children.push(Node::Element(
            Element::new("Override")
                .with("PartName", format!("/{part}"))
                .with("ContentType", content_type),
        ));
    }

    pub fn remove(&mut self, part: &str) {
        let path = format!("/{part}");
        self.root.children.retain(|n| {
            !matches!(n, Node::Element(e) if e.name == "Override"
                && e.attr("PartName").is_some_and(|v| v.eq_ignore_ascii_case(&path)))
        });
    }

    pub fn to_xml(&self) -> String {
        format!("{}{}", xml::DECLARATION, self.root.to_xml())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Package {
        Package::from_parts(&[
            ("[Content_Types].xml", b"<Types/>"),
            ("word/document.xml", b"<d/>"),
            ("custom/blob.bin", &[1, 2, 3]),
        ])
        .unwrap()
    }

    #[test]
    fn save_changes_only_what_is_asked() {
        let mut changes = Changes::new();
        changes.insert("word/document.xml".into(), Some(b"<new/>".to_vec()));
        changes.insert("word/extra.xml".into(), Some(b"<x/>".to_vec()));
        let saved = Package::open(sample().save(changes).unwrap()).unwrap();
        assert_eq!(saved.read_text("word/document.xml").unwrap(), "<new/>");
        assert_eq!(saved.read_text("WORD/extra.xml").unwrap(), "<x/>");
        assert_eq!(saved.read("custom/blob.bin").unwrap(), [1, 2, 3]);
        let mut removal = Changes::new();
        removal.insert("custom/blob.bin".into(), None);
        let saved = Package::open(sample().save(removal).unwrap()).unwrap();
        assert!(!saved.contains("custom/blob.bin"));
    }

    #[test]
    fn unsafe_names_are_rejected() {
        for name in ["../evil", "/abs", "C:/x", "a/../../b", "a\\..\\b"] {
            assert!(Package::from_parts(&[(name, b"x")]).is_err(), "{name}");
        }
    }

    #[test]
    fn compression_bombs_are_rejected() {
        let zeros = vec![0u8; 24 * 1024 * 1024];
        let error = Package::from_parts(&[("a.xml", &zeros)]).unwrap_err();
        assert_eq!(error.code(), "too_large");
    }

    #[test]
    fn truncated_packages_do_not_panic() {
        let bytes = sample().save(Changes::new()).unwrap();
        for cut in (0..bytes.len()).step_by(7) {
            if let Ok(package) = Package::open(bytes[..cut].to_vec()) {
                let _ = package.read("word/document.xml");
            }
        }
    }

    #[test]
    fn targets_resolve() {
        assert_eq!(
            resolve("word/document.xml", "media/a.png"),
            "word/media/a.png"
        );
        assert_eq!(
            resolve("ppt/slides/slide1.xml", "../media/a.png"),
            "ppt/media/a.png"
        );
        assert_eq!(resolve("word/document.xml", "/word/x.xml"), "word/x.xml");
        assert_eq!(resolve("a.xml", "../../../x"), "x");
        assert_eq!(rels_name(""), "_rels/.rels");
        assert_eq!(
            rels_name("word/document.xml"),
            "word/_rels/document.xml.rels"
        );
    }

    #[test]
    fn relationship_ids_are_unique() {
        let mut rels = Relationships::default();
        let a = rels.ensure("image", "media/a.png", false);
        let b = rels.ensure("image", "media/b.png", false);
        assert_ne!(a, b);
        assert_eq!(a, rels.ensure("image", "media/a.png", false));
    }

    #[test]
    fn structural_problems_are_found() {
        let types = b"<Types><Default Extension=\"xml\" ContentType=\"a/xml\"/>\
            <Default Extension=\"rels\" ContentType=\"r\"/><Override PartName=\"/gone.xml\" ContentType=\"x\"/></Types>";
        let package = Package::from_parts(&[
            ("[Content_Types].xml", types),
            ("a.xml", b"<a xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" r:id=\"rId9\"/>"),
            ("_rels/a.xml.rels", b"<Relationships><Relationship Id=\"rId1\" Type=\"t\" Target=\"no.xml\"/></Relationships>"),
            ("b.bin", b"1"),
            ("c.xml", b"<open>"),
        ])
        .unwrap();
        assert_eq!(package.problems().len(), 5, "{:?}", package.problems());
    }
}
