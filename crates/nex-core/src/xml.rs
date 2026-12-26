//! XML reading and writing for Office parts.
//!
//! Parts are streamed. A single paragraph, row or shape is read into an [`Element`],
//! converted, and dropped, so memory use does not follow the size of the part.
//! Well-known namespaces are renamed to their usual prefixes, so that readers can match
//! `w:p` whatever prefix the producing application chose.

use quick_xml::events::{BytesStart, Event};
use quick_xml::reader::Reader;

use crate::{Error, Result};

const MAX_DEPTH: usize = 256;

/// Reads a number from a file. Refuses infinity, NaN and sizes that would overflow in later
/// arithmetic: they turn into `null` in JSON, and the document could no longer be saved.
pub fn number(text: &str) -> Option<f64> {
    let value: f64 = text.trim().parse().ok()?;
    (value.abs() < 1e100).then_some(value)
}

/// `(prefix, transitional namespace, strict namespace)`
const KNOWN: &[(&str, &str, &str)] = &[
    (
        "w",
        "http://schemas.openxmlformats.org/wordprocessingml/2006/main",
        "http://purl.oclc.org/ooxml/wordprocessingml/main",
    ),
    (
        "",
        "http://schemas.openxmlformats.org/spreadsheetml/2006/main",
        "http://purl.oclc.org/ooxml/spreadsheetml/main",
    ),
    (
        "p",
        "http://schemas.openxmlformats.org/presentationml/2006/main",
        "http://purl.oclc.org/ooxml/presentationml/main",
    ),
    (
        "a",
        "http://schemas.openxmlformats.org/drawingml/2006/main",
        "http://purl.oclc.org/ooxml/drawingml/main",
    ),
    (
        "r",
        "http://schemas.openxmlformats.org/officeDocument/2006/relationships",
        "http://purl.oclc.org/ooxml/officeDocument/relationships",
    ),
    (
        "wp",
        "http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing",
        "http://purl.oclc.org/ooxml/drawingml/wordprocessingDrawing",
    ),
    (
        "pic",
        "http://schemas.openxmlformats.org/drawingml/2006/picture",
        "http://purl.oclc.org/ooxml/drawingml/picture",
    ),
    (
        "c",
        "http://schemas.openxmlformats.org/drawingml/2006/chart",
        "http://purl.oclc.org/ooxml/drawingml/chart",
    ),
    (
        "xdr",
        "http://schemas.openxmlformats.org/drawingml/2006/spreadsheetDrawing",
        "http://purl.oclc.org/ooxml/drawingml/spreadsheetDrawing",
    ),
    (
        "mc",
        "http://schemas.openxmlformats.org/markup-compatibility/2006",
        "",
    ),
    (
        "",
        "http://schemas.openxmlformats.org/package/2006/relationships",
        "",
    ),
    (
        "",
        "http://schemas.openxmlformats.org/package/2006/content-types",
        "",
    ),
    (
        "table",
        "urn:oasis:names:tc:opendocument:xmlns:table:1.0",
        "",
    ),
    ("text", "urn:oasis:names:tc:opendocument:xmlns:text:1.0", ""),
    (
        "office",
        "urn:oasis:names:tc:opendocument:xmlns:office:1.0",
        "",
    ),
];

#[derive(Debug, Clone, PartialEq)]
pub enum Node {
    Element(Element),
    Text(String),
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Element {
    pub name: String,
    pub attrs: Vec<(String, String)>,
    pub children: Vec<Node>,
}

impl Element {
    pub fn new(name: &str) -> Self {
        Self {
            name: name.into(),
            ..Self::default()
        }
    }

    #[must_use]
    pub fn with(mut self, name: &str, value: impl ToString) -> Self {
        self.attrs.push((name.into(), value.to_string()));
        self
    }

    #[must_use]
    pub fn push(mut self, child: Element) -> Self {
        self.children.push(Node::Element(child));
        self
    }

    #[must_use]
    pub fn text(mut self, text: &str) -> Self {
        self.children.push(Node::Text(text.into()));
        self
    }

    pub fn attr(&self, name: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_str())
    }

    pub fn attr_f64(&self, name: &str) -> Option<f64> {
        number(self.attr(name)?)
    }

    pub fn set_attr(&mut self, name: &str, value: impl ToString) {
        let value = value.to_string();
        match self.attrs.iter_mut().find(|(n, _)| n == name) {
            Some((_, old)) => *old = value,
            None => self.attrs.push((name.into(), value)),
        }
    }

    pub fn elements(&self) -> impl DoubleEndedIterator<Item = &Element> {
        self.children.iter().filter_map(|n| match n {
            Node::Element(e) => Some(e),
            Node::Text(_) => None,
        })
    }

    pub fn child(&self, name: &str) -> Option<&Element> {
        self.elements().find(|e| e.name == name)
    }

    pub fn child_mut(&mut self, name: &str) -> Option<&mut Element> {
        self.children.iter_mut().find_map(|n| match n {
            Node::Element(e) if e.name == name => Some(e),
            _ => None,
        })
    }

    /// Follows a chain of child names.
    pub fn path(&self, names: &[&str]) -> Option<&Element> {
        names.iter().try_fold(self, |e, name| e.child(name))
    }

    /// Depth-first search for the first descendant called `name`.
    pub fn find(&self, name: &str) -> Option<&Element> {
        self.elements().find_map(|e| {
            if e.name == name {
                Some(e)
            } else {
                e.find(name)
            }
        })
    }

    /// All text below this element.
    pub fn text_content(&self) -> String {
        fn walk(element: &Element, out: &mut String) {
            for node in &element.children {
                match node {
                    Node::Text(t) => out.push_str(t),
                    Node::Element(e) => walk(e, out),
                }
            }
        }
        let mut out = String::new();
        walk(self, &mut out);
        out
    }

    pub fn write(&self, out: &mut String) {
        out.push('<');
        out.push_str(&self.name);
        for (name, value) in &self.attrs {
            out.push(' ');
            out.push_str(name);
            out.push_str("=\"");
            escape_into(value, out);
            out.push('"');
        }
        if self.children.is_empty() {
            out.push_str("/>");
            return;
        }
        out.push('>');
        for node in &self.children {
            match node {
                Node::Text(t) => escape_into(t, out),
                Node::Element(e) => e.write(out),
            }
        }
        out.push_str("</");
        out.push_str(&self.name);
        out.push('>');
    }

    pub fn to_xml(&self) -> String {
        let mut out = String::new();
        self.write(&mut out);
        out
    }
}

/// Escapes text for element content and attribute values, dropping characters XML 1.0 forbids.
pub fn escape_into(text: &str, out: &mut String) {
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\n' => out.push_str("&#10;"),
            '\t' => out.push_str("&#9;"),
            '\r' => out.push_str("&#13;"),
            '\u{0}'..='\u{1f}' | '\u{fffe}' | '\u{ffff}' => {}
            _ => out.push(c),
        }
    }
}

pub fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 8);
    escape_into(text, &mut out);
    out
}

#[derive(Debug)]
pub enum Token {
    /// An element was opened. Its children follow unless `empty`.
    Open {
        element: Element,
        empty: bool,
    },
    Close(String),
    Text(String),
    End,
}

/// Pull parser over one part.
pub struct XmlReader<'a> {
    reader: Reader<&'a [u8]>,
    /// `(document prefix, canonical prefix, depth it was declared at)`
    renames: Vec<(String, String, usize)>,
    depth: usize,
}

impl<'a> XmlReader<'a> {
    pub fn new(text: &'a str) -> Self {
        Self {
            reader: Reader::from_str(text),
            renames: Vec::new(),
            depth: 0,
        }
    }

    pub fn next_token(&mut self) -> Result<Token> {
        loop {
            let event = self
                .reader
                .read_event()
                .map_err(|e| Error::malformed(format!("invalid XML: {e}")))?;
            return Ok(match event {
                Event::Start(start) => {
                    self.depth += 1;
                    if self.depth > MAX_DEPTH {
                        return Err(Error::malformed("XML is nested too deeply"));
                    }
                    let element = self.convert(&start)?;
                    Token::Open {
                        element,
                        empty: false,
                    }
                }
                Event::Empty(start) => {
                    self.depth += 1;
                    let element = self.convert(&start)?;
                    self.leave();
                    Token::Open {
                        element,
                        empty: true,
                    }
                }
                Event::End(end) => {
                    let name = self.rename(end.name().0, false);
                    self.leave();
                    Token::Close(name)
                }
                Event::Text(text) => Token::Text(text.xml10_content().into_owned()),
                Event::CData(text) => Token::Text(text.xml10_content().into_owned()),
                Event::GeneralRef(reference) => {
                    let resolved = reference
                        .resolve_char_ref()
                        .map_err(|e| Error::malformed(format!("invalid XML: {e}")))?;
                    let c = match resolved {
                        Some(c) => c,
                        None => match reference.xml10_content().as_ref() {
                            "amp" => '&',
                            "lt" => '<',
                            "gt" => '>',
                            "quot" => '"',
                            "apos" => '\'',
                            other => {
                                return Err(Error::malformed(format!("unknown entity &{other};")));
                            }
                        },
                    };
                    Token::Text(c.into())
                }
                Event::DocType(_) => {
                    return Err(Error::malformed(
                        "document type definitions are not allowed",
                    ));
                }
                Event::Eof => {
                    if self.depth != 0 {
                        return Err(Error::malformed("the XML ends unexpectedly"));
                    }
                    Token::End
                }
                Event::Comment(_) | Event::Decl(_) | Event::PI(_) => continue,
            });
        }
    }

    fn leave(&mut self) {
        self.renames.retain(|(_, _, at)| *at < self.depth);
        self.depth = self.depth.saturating_sub(1);
    }

    fn convert(&mut self, start: &BytesStart<'_>) -> Result<Element> {
        let mut raw = Vec::new();
        for attribute in start.attributes() {
            let attribute =
                attribute.map_err(|e| Error::malformed(format!("invalid XML attribute: {e}")))?;
            let value = attribute
                .normalized_value(quick_xml::XmlVersion::Implicit1_0)
                .map_err(|e| Error::malformed(format!("invalid XML attribute: {e}")))?;
            raw.push((attribute.key.0.to_owned(), value.into_owned()));
        }
        for (name, value) in &mut raw {
            let prefix = match name.strip_prefix("xmlns") {
                Some("") => "",
                Some(rest) if rest.starts_with(':') => &rest[1..],
                _ => continue,
            };
            let known = KNOWN
                .iter()
                .find(|(_, uri, strict)| value == uri || (!strict.is_empty() && value == strict));
            let canonical = known.map_or(prefix, |k| k.0).to_owned();
            self.renames
                .push((prefix.to_owned(), canonical.clone(), self.depth));
            if let Some(known) = known {
                *value = known.1.to_owned();
            }
            *name = if canonical.is_empty() {
                "xmlns".into()
            } else {
                format!("xmlns:{canonical}")
            };
        }
        let mut attrs: Vec<(String, String)> = Vec::with_capacity(raw.len());
        for (name, value) in raw {
            let name = if name.starts_with("xmlns") {
                name
            } else {
                self.rename(&name, true)
            };
            if !attrs.iter().any(|(n, _)| *n == name) {
                attrs.push((name, value));
            }
        }
        Ok(Element {
            name: self.rename(start.name().0, false),
            attrs,
            children: Vec::new(),
        })
    }

    fn rename(&self, name: &str, is_attribute: bool) -> String {
        let (prefix, local) = name.split_once(':').unwrap_or(("", name));
        if prefix.is_empty() && is_attribute {
            return name.to_owned();
        }
        match self
            .renames
            .iter()
            .rev()
            .find(|(from, _, _)| from == prefix)
        {
            Some((_, to, _)) if to.is_empty() => local.to_owned(),
            Some((_, to, _)) => format!("{to}:{local}"),
            None => name.to_owned(),
        }
    }

    /// Reads the children of an element that was just opened, up to its end tag.
    pub fn finish(&mut self, mut element: Element, empty: bool) -> Result<Element> {
        if empty {
            return Ok(element);
        }
        let mut stack: Vec<Element> = Vec::new();
        loop {
            match self.next_token()? {
                Token::Open {
                    element: child,
                    empty: true,
                } => element.children.push(Node::Element(child)),
                Token::Open { element: child, .. } => {
                    stack.push(std::mem::replace(&mut element, child));
                }
                Token::Text(text) => match element.children.last_mut() {
                    Some(Node::Text(existing)) => existing.push_str(&text),
                    _ => element.children.push(Node::Text(text)),
                },
                Token::Close(_) => match stack.pop() {
                    Some(mut parent) => {
                        drop_layout_whitespace(&mut element);
                        parent.children.push(Node::Element(element));
                        element = parent;
                    }
                    None => {
                        drop_layout_whitespace(&mut element);
                        return Ok(element);
                    }
                },
                Token::End => return Err(Error::malformed("the XML ends unexpectedly")),
            }
        }
    }

    pub fn skip(&mut self, empty: bool) -> Result<()> {
        if empty {
            return Ok(());
        }
        let target = self.depth;
        loop {
            match self.next_token()? {
                Token::Close(_) if self.depth < target => return Ok(()),
                Token::End => return Err(Error::malformed("the XML ends unexpectedly")),
                _ => {}
            }
        }
    }
}

/// Indentation between elements is not content.
fn drop_layout_whitespace(element: &mut Element) {
    if element.children.len() > 1 && element.elements().next().is_some() {
        element
            .children
            .retain(|n| !matches!(n, Node::Text(t) if t.trim().is_empty()));
    }
}

/// Reads a whole part into memory. Only for parts known to be small.
pub fn parse(text: &str) -> Result<Element> {
    let mut reader = XmlReader::new(text);
    loop {
        match reader.next_token()? {
            Token::Open { element, empty } => return reader.finish(element, empty),
            Token::End => return Err(Error::malformed("the XML part is empty")),
            _ => {}
        }
    }
}

/// Parses a fragment captured earlier with [`Element::to_xml`]. Prefixes stay as written.
pub fn parse_fragment(text: &str) -> Result<Element> {
    parse(text)
}

pub const DECLARATION: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_from_files_are_finite() {
        assert_eq!(number(" -2.5 "), Some(-2.5));
        assert_eq!(number("1e20"), Some(1e20));
        for bad in [
            "",
            "x",
            "NaN",
            "inf",
            "-infinity",
            "1e999",
            "1e308",
            "-1e308",
        ] {
            assert_eq!(number(bad), None, "{bad}");
        }
    }

    #[test]
    fn renames_known_namespaces() {
        let xml = r#"<x:document xmlns:x="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><x:p x:id="1"/></x:document>"#;
        let root = parse(xml).unwrap();
        assert_eq!(root.name, "w:document");
        assert_eq!(root.child("w:p").unwrap().attr("w:id"), Some("1"));
        assert!(root.attr("xmlns:w").is_some());
    }

    #[test]
    fn default_namespace_can_become_prefixed() {
        let xml =
            r#"<sst xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><si/></sst>"#;
        assert_eq!(parse(xml).unwrap().name, "sst");
        let prefixed = r#"<x:sst xmlns:x="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><x:si/></x:sst>"#;
        assert!(parse(prefixed).unwrap().child("si").is_some());
    }

    #[test]
    fn text_and_entities_round_trip() {
        let root =
            parse("<a><t xml:space=\"preserve\"> x &amp; &lt;y&gt; &#601; </t></a>").unwrap();
        assert_eq!(root.text_content(), " x & <y> ə ");
        let again = parse(&root.to_xml()).unwrap();
        assert_eq!(root, again);
    }

    #[test]
    fn whitespace_only_text_is_kept_in_leaves() {
        let root = parse("<a>\n  <t> </t>\n</a>").unwrap();
        assert_eq!(root.child("t").unwrap().text_content(), " ");
        assert_eq!(root.children.len(), 1);
    }

    #[test]
    fn hostile_xml_is_rejected() {
        assert!(parse("<!DOCTYPE a [<!ENTITY x 'y'>]><a>&x;</a>").is_err());
        assert!(parse("<a>&undefined;</a>").is_err());
        assert!(parse("<a><b></a>").is_err());
        assert!(parse("<a>").is_err());
        assert!(parse("").is_err());
        let deep = "<a>".repeat(5000);
        assert!(parse(&deep).is_err());
    }

    #[test]
    fn forbidden_characters_are_removed() {
        assert_eq!(escape("a\u{1}b\u{b}c"), "abc");
    }

    #[test]
    fn skip_stops_at_the_matching_end() {
        let mut reader = XmlReader::new("<a><b><b/><c>t</c></b><d/></a>");
        reader.next_token().unwrap();
        reader.next_token().unwrap();
        reader.skip(false).unwrap();
        assert!(
            matches!(reader.next_token().unwrap(), Token::Open { element, .. } if element.name == "d")
        );
    }
}
