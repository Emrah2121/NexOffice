#![allow(clippy::unwrap_used, reason = "test code")]

use nex_core::xml::Element;
use nex_core::{MediaStore, Package};
use nex_writer::{
    HeaderFooter, HfParagraph, ListLevel, Mark, Node, WriterFile, blank, read_docx, write_docx,
};

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x05\0\0\0\x07\x08\x06\0\0\0";

fn save_and_open(
    file: &WriterFile,
    original: Option<&Package>,
    media: &MediaStore,
) -> (WriterFile, Package) {
    let (bytes, warnings) = write_docx(file, original, media).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    let package = Package::open(bytes).unwrap();
    assert_eq!(package.problems(), Vec::<String>::new());
    let (again, _) = read_docx(&package, &mut MediaStore::default()).unwrap();
    (again, package)
}

fn para(content: Vec<Node>) -> Node {
    Node::new("paragraph").containing(content)
}

fn styled(text: &str, marks: Vec<Mark>) -> Node {
    let mut node = Node::text(text);
    node.marks = marks;
    node
}

fn with_body(body: &str) -> Package {
    let base = Package::open(
        write_docx(&blank().unwrap(), None, &MediaStore::default())
            .unwrap()
            .0,
    )
    .unwrap();
    let xml = format!(
        "<w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" \
         xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" \
         xmlns:w14=\"http://schemas.microsoft.com/office/word/2010/wordml\"><w:body>{body}</w:body></w:document>"
    );
    let mut changes = nex_core::opc::Changes::new();
    changes.insert("word/document.xml".into(), Some(xml.into_bytes()));
    changes.insert("custom/unknown.bin".into(), Some(vec![1, 2, 3]));
    let mut types = base.content_types().unwrap();
    types.ensure_default("bin", "application/octet-stream");
    changes.insert(
        "[Content_Types].xml".into(),
        Some(types.to_xml().into_bytes()),
    );
    Package::open(base.save(changes).unwrap()).unwrap()
}

fn body_of(package: &Package) -> Element {
    package
        .read_xml("word/document.xml")
        .unwrap()
        .child("w:body")
        .unwrap()
        .clone()
}

#[test]
fn formatting_round_trips() {
    let marks = vec![
        Mark::new("bold").with("on", true),
        Mark::new("italic").with("on", false),
        Mark::new("underline").with("style", "single"),
        Mark::new("strike"),
        Mark::new("color").with("color", "#c00000"),
        Mark::new("highlight").with("color", "#ffff00"),
        Mark::new("font").with("family", "Arial"),
        Mark::new("vert").with("align", "superscript"),
        Mark::new("size").with("size", 13.5),
    ];
    let mut file = blank().unwrap();
    file.doc.content = vec![
        para(vec![styled("Title", vec![])])
            .with("style", "Heading1")
            .with("align", "center"),
        para(vec![
            styled(" a\tb & <c> ", marks.clone()),
            Node::new("hard_break"),
            styled(
                "custom",
                vec![Mark::new("highlight").with("color", "#123456")],
            ),
        ])
        .with("indent", 36.0)
        .with("firstLine", -18.0)
        .with("before", 6.0)
        .with("after", 0.0)
        .with("line", 1.5)
        .with("breakBefore", true),
        para(vec![
            styled(
                "web",
                vec![Mark::new("link").with("href", "https://example.com/?a=1&b=2")],
            ),
            Node::new("page_break"),
        ]),
    ];
    let (again, _) = save_and_open(&file, None, &MediaStore::default());
    assert_eq!(again.doc, file.doc);
}

#[test]
fn new_lists_become_numbering() {
    let level = |format: &str, text: &str, indent: f64| ListLevel {
        format: format.into(),
        text: text.into(),
        start: 1,
        indent,
        hanging: 18.0,
    };
    let mut file = blank().unwrap();
    file.lists.insert(
        "n1".into(),
        vec![level("bullet", "•", 36.0), level("bullet", "◦", 72.0)],
    );
    file.lists
        .insert("n2".into(), vec![level("decimal", "%1.", 36.0)]);
    file.doc.content = vec![
        para(vec![Node::text("a")])
            .with("list", "n1")
            .with("level", 0),
        para(vec![Node::text("b")])
            .with("list", "n1")
            .with("level", 1),
        para(vec![Node::text("c")])
            .with("list", "n2")
            .with("level", 0),
    ];
    let (again, package) = save_and_open(&file, None, &MediaStore::default());
    let ids: Vec<_> = again
        .doc
        .content
        .iter()
        .map(|n| n.str("list").unwrap().to_owned())
        .collect();
    assert_eq!(ids[0], ids[1]);
    assert_ne!(ids[0], ids[2]);
    assert_eq!(again.lists[&ids[0]], file.lists["n1"]);
    assert_eq!(again.lists[&ids[2]], file.lists["n2"]);
    // Definitions must come before instances, or Word rejects the part.
    let numbering = package.read_xml("word/numbering.xml").unwrap();
    let names: Vec<_> = numbering.elements().map(|e| e.name.as_str()).collect();
    assert_eq!(names, ["w:abstractNum", "w:abstractNum", "w:num", "w:num"]);
}

#[test]
fn merged_table_cells_round_trip() {
    let cell = |text: &str, cols: u32, rows: u32| {
        let widths = vec![serde_json::json!(100.0); cols as usize];
        Node::new("table_cell")
            .with("colspan", cols)
            .with("rowspan", rows)
            .with("colwidth", widths)
            .containing(vec![para(vec![Node::text(text)])])
    };
    let row = |cells: Vec<Node>| Node::new("table_row").containing(cells);
    let mut file = blank().unwrap();
    let shaded = cell("a", 1, 2).with("background", "#ddeeff");
    file.doc.content = vec![
        Node::new("table").with("borders", true).containing(vec![
            row(vec![shaded, cell("b", 2, 1)]),
            row(vec![cell("c", 1, 1), cell("d", 1, 1)]),
        ]),
        para(vec![]),
    ];
    let (again, _) = save_and_open(&file, None, &MediaStore::default());
    let shape: Vec<Vec<(String, f64, f64)>> = again.doc.content[0]
        .content
        .iter()
        .map(|r| {
            r.content
                .iter()
                .map(|c| {
                    (
                        c.plain_text(),
                        c.num("colspan").unwrap(),
                        c.num("rowspan").unwrap(),
                    )
                })
                .collect()
        })
        .collect();
    assert_eq!(
        shape,
        [
            vec![("a".into(), 1.0, 2.0), ("b".into(), 2.0, 1.0)],
            vec![("c".into(), 1.0, 1.0), ("d".into(), 1.0, 1.0)]
        ]
    );
    assert_eq!(
        again.doc.content[0].content[0].content[0].str("background"),
        Some("#ddeeff")
    );
}

#[test]
fn images_headers_and_page_round_trip() {
    let mut media = MediaStore::default();
    let id = media.add(PNG.to_vec(), None).unwrap();
    let mut file = blank().unwrap();
    file.page.width = 297.0;
    file.page.height = 210.0;
    file.page.left = 10.0;
    file.doc.content = vec![para(vec![
        Node::new("image")
            .with("media", id)
            .with("width", 120.0)
            .with("height", 80.0)
            .with("alt", "A \"chart\""),
    ])];
    file.header = HeaderFooter {
        paragraphs: vec![HfParagraph {
            text: "Report".into(),
            align: Some("right".into()),
        }],
        complex: false,
        changed: true,
    };
    file.footer = HeaderFooter {
        paragraphs: vec![HfParagraph {
            text: "Page {page} of {pages}".into(),
            align: Some("center".into()),
        }],
        complex: false,
        changed: true,
    };
    let (again, package) = save_and_open(&file, None, &media);
    let image = &again.doc.content[0].content[0];
    assert_eq!(
        (image.num("width"), image.num("height")),
        (Some(120.0), Some(80.0))
    );
    assert_eq!(image.str("alt"), Some("A \"chart\""));
    assert_eq!(again.header.paragraphs, file.header.paragraphs);
    assert_eq!(again.footer.paragraphs, file.footer.paragraphs);
    assert!((again.page.width - 297.0).abs() < 0.02 && (again.page.left - 10.0).abs() < 0.02);
    let size = body_of(&package)
        .path(&["w:sectPr", "w:pgSz"])
        .cloned()
        .unwrap();
    assert_eq!(size.attr("w:orient"), Some("landscape"));
}

#[test]
fn unknown_content_survives_editing() {
    let package = with_body(
        "<w:p><w:pPr><w:keepNext/><w:pBdr><w:top w:val=\"single\" w:sz=\"4\" w:space=\"1\" w:color=\"auto\"/></w:pBdr>\
         <w:spacing w:before=\"120\" w:line=\"300\" w:lineRule=\"exact\"/></w:pPr>\
         <w:bookmarkStart w:id=\"0\" w:name=\"here\"/><w:r><w:rPr><w:b/><w:caps/><w:color w:val=\"2F5496\" w:themeColor=\"accent1\"/></w:rPr><w:t>Bold caps</w:t></w:r>\
         <w:bookmarkEnd w:id=\"0\"/><w:r><w:footnoteReference w:id=\"2\"/></w:r></w:p>\
         <w:sdt><w:sdtPr><w14:checkbox/></w:sdtPr><w:sdtContent><w:p><w:r><w:t>Inside</w:t></w:r></w:p></w:sdtContent></w:sdt>\
         <w:p><w:pPr><w:sectPr><w:pgSz w:w=\"5000\" w:h=\"6000\"/></w:sectPr></w:pPr></w:p>\
         <w:p><w:ins w:id=\"9\" w:author=\"A\"><w:r><w:t>added</w:t></w:r></w:ins><w:del w:id=\"8\" w:author=\"A\"><w:r><w:delText>gone</w:delText></w:r></w:del></w:p>\
         <w:sectPr><w:pgSz w:w=\"11906\" w:h=\"16838\"/><w:cols w:num=\"2\"/></w:sectPr>",
    );
    let (mut file, warnings) = read_docx(&package, &mut MediaStore::default()).unwrap();
    assert!(warnings[0].contains("footnote") && warnings[0].contains("content control"));
    assert!(warnings.iter().any(|w| w.contains("2 sections")));
    // The user makes the first run italic and centres the paragraph.
    let first = &mut file.doc.content[0];
    first.set("align", "center");
    let run = first.content.iter_mut().find(|n| n.kind == "text").unwrap();
    run.marks.push(Mark::new("italic").with("on", true));

    let bytes = write_docx(&file, Some(&package), &MediaStore::default())
        .unwrap()
        .0;
    let saved = Package::open(bytes).unwrap();
    assert_eq!(saved.read("custom/unknown.bin").unwrap(), [1, 2, 3]);
    let xml = body_of(&saved).to_xml();
    for expected in [
        "<w:keepNext/><w:pBdr>",
        "<w:spacing w:before=\"120\" w:line=\"300\" w:lineRule=\"exact\"/><w:jc w:val=\"center\"/>",
        "<w:bookmarkStart w:id=\"0\" w:name=\"here\"/>",
        "<w:b/><w:i/><w:caps/><w:color w:val=\"2F5496\" w:themeColor=\"accent1\"/>",
        "<w:footnoteReference w:id=\"2\"/>",
        "<w14:checkbox/>",
        "<w:sectPr><w:pgSz w:w=\"5000\" w:h=\"6000\"/></w:sectPr>",
        "<w:ins w:id=\"9\" w:author=\"A\"><w:r><w:t xml:space=\"preserve\">added</w:t></w:r></w:ins>",
        "<w:delText>gone</w:delText>",
        "<w:cols w:num=\"2\"/>",
    ] {
        assert!(xml.contains(expected), "missing {expected}\nin {xml}");
    }
}

#[test]
fn style_numbering_is_not_duplicated_and_can_be_removed() {
    let base =
        with_body("<w:p><w:pPr><w:pStyle w:val=\"Bul\"/></w:pPr><w:r><w:t>x</w:t></w:r></w:p>");
    let mut changes = nex_core::opc::Changes::new();
    let w = "xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"";
    changes.insert("word/styles.xml".into(), Some(format!("<w:styles {w}><w:style w:type=\"paragraph\" w:styleId=\"Bul\"><w:name w:val=\"Bul\"/><w:pPr><w:numPr><w:numId w:val=\"4\"/></w:numPr></w:pPr></w:style></w:styles>").into_bytes()));
    changes.insert("word/numbering.xml".into(), Some(format!("<w:numbering {w}><w:abstractNum w:abstractNumId=\"0\"><w:lvl w:ilvl=\"0\"><w:numFmt w:val=\"bullet\"/><w:lvlText w:val=\"\u{f0b7}\"/></w:lvl></w:abstractNum><w:num w:numId=\"4\"><w:abstractNumId w:val=\"0\"/></w:num></w:numbering>").into_bytes()));
    let package = Package::open(base.save(changes).unwrap()).unwrap();
    let (file, _) = read_docx(&package, &mut MediaStore::default()).unwrap();
    assert_eq!(file.doc.content[0].str("list"), Some("4"));
    assert_eq!(file.lists["4"][0].text, "•");
    let (_, saved) = save_and_open(&file, Some(&package), &MediaStore::default());
    assert!(!body_of(&saved).to_xml().contains("numPr"));
    // Switching the list off needs an explicit "no numbering", which must also survive reading.
    let mut off = file.clone();
    off.doc.content[0].set("list", "0");
    off.doc.content[0].set("listFromStyle", false);
    let (again, saved) = save_and_open(&off, Some(&package), &MediaStore::default());
    assert!(body_of(&saved).to_xml().contains("<w:numId w:val=\"0\"/>"));
    assert_eq!(again.doc.content[0].str("list"), Some("0"));
}

#[test]
fn damaged_documents_are_errors_not_panics() {
    for body in [
        "<w:p>",
        "<w:tbl><w:tr><w:tc/></w:tr></w:tbl>",
        "<w:tbl/>",
        "<w:tbl><w:tr><w:tc><w:tcPr><w:vMerge/><w:gridSpan w:val=\"99999999\"/></w:tcPr></w:tc></w:tr></w:tbl>",
        "<w:p><w:r><w:rPr><w:sz w:val=\"-5\"/><w:color w:val=\"é\"/></w:rPr><w:t>x</w:t></w:r></w:p>",
        "<w:sectPr><w:pgSz w:w=\"0\" w:h=\"NaN\"/></w:sectPr>",
        "<w:p><w:r><w:drawing/></w:r><w:hyperlink r:id=\"nope\"><w:r><w:t>y</w:t></w:r></w:hyperlink></w:p>",
    ] {
        let package = with_body(body);
        if let Ok((file, _)) = read_docx(&package, &mut MediaStore::default()) {
            write_docx(&file, Some(&package), &MediaStore::default()).unwrap();
        }
    }
}

/// Files made by Microsoft Word. Saving without edits must not change the text or structure.
#[test]
fn office_fixtures_round_trip() {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fixtures");
    let mut seen = 0;
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|e| e != "docx") {
            continue;
        }
        seen += 1;
        let package = Package::open(std::fs::read(&path).unwrap()).unwrap();
        let mut media = MediaStore::default();
        let (file, _) = read_docx(&package, &mut media).unwrap();
        let (bytes, _) = write_docx(&file, Some(&package), &media).unwrap();
        let saved = Package::open(bytes).unwrap();
        assert_eq!(saved.problems(), Vec::<String>::new());
        let (again, _) = read_docx(&saved, &mut MediaStore::default()).unwrap();
        assert_eq!(file.doc, again.doc, "{}", path.display());
        assert_eq!(file.page, again.page);
        assert_eq!(file.header, again.header);
        for name in package.names() {
            assert!(saved.contains(name), "{name} was lost");
        }
    }
    assert!(seen > 0, "no fixtures; run scripts/make-fixtures.ps1");
}

#[test]
fn hyperlink_fields_become_links_and_other_fields_are_kept() {
    let field = |instruction: &str, result: &str| {
        format!(
            "<w:p><w:r><w:fldChar w:fldCharType=\"begin\"/></w:r>\
             <w:r><w:instrText xml:space=\"preserve\">{instruction}</w:instrText></w:r>\
             <w:r><w:fldChar w:fldCharType=\"separate\"/></w:r><w:r><w:t>{result}</w:t></w:r>\
             <w:r><w:fldChar w:fldCharType=\"end\"/></w:r><w:r><w:t>after</w:t></w:r></w:p>"
        )
    };
    let package = with_body(&format!(
        "{}{}{}",
        field(
            " HYPERLINK &quot;https://a.example/x&quot; \\l &quot;part&quot; \\o &quot;Tip&quot; ",
            "site"
        ),
        field(" HYPERLINK \\l &quot;mark&quot;", "place"),
        field(" PAGE ", "3"),
    ));
    let (file, _) = read_docx(&package, &mut MediaStore::default()).unwrap();
    let link = |i: usize| file.doc.content[i].content[0].marks[0].str("href");
    assert_eq!(link(0), Some("https://a.example/x#part"));
    assert_eq!(link(1), Some("#mark"));
    assert_eq!(file.doc.content[0].content.len(), 2);
    assert_eq!(file.doc.content[2].content.len(), 6);
    let (again, _) = save_and_open(&file, Some(&package), &MediaStore::default());
    assert_eq!(file.doc, again.doc);
}
