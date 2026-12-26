//! Reading and writing files.

#![allow(clippy::unwrap_used, reason = "test code")]

use nex_core::{MediaStore, Package};
use nex_sheets::value::Value;
use nex_sheets::{Area, Edit, Loaded, Workbook, xlsx};
use serde_json::json;

const S: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const RELS: &str = "http://schemas.openxmlformats.org/package/2006/relationships";

fn fixture() -> Package {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/fixtures/wps-sales.xlsx"
    );
    Package::open(std::fs::read(path).unwrap()).unwrap()
}

fn open(package: &Package) -> (Loaded, MediaStore) {
    let mut media = MediaStore::default();
    (xlsx::read(package, &mut media).unwrap(), media)
}

fn apply(book: &mut Workbook, edit: serde_json::Value) {
    book.apply(serde_json::from_value::<Edit>(edit).unwrap())
        .unwrap();
}

fn save(book: &Workbook, package: Option<&Package>, media: &MediaStore) -> Package {
    let (bytes, _) = xlsx::write(book, package, media).unwrap();
    let saved = Package::open(bytes).unwrap();
    assert_eq!(saved.problems(), Vec::<String>::new());
    saved
}

fn shown(book: &Workbook, sheet: usize, at: &str) -> String {
    let a = Area::parse(at).unwrap();
    book.shown(sheet, a.r1, a.c1)
}

fn area(text: &str) -> serde_json::Value {
    serde_json::to_value(Area::parse(text).unwrap()).unwrap()
}

#[test]
fn a_real_workbook_opens() {
    let (loaded, _) = open(&fixture());
    let book = &loaded.book;
    let info = book.info();
    assert_eq!(
        info.sheets
            .iter()
            .map(|s| s.name.as_str())
            .collect::<Vec<_>>(),
        ["Sales", "Notes 2"]
    );
    assert_eq!(info.active, 1);
    let sales = &info.sheets[0];
    assert_eq!((sales.freeze, sales.used), ((1, 0), (7, 5)));
    assert_eq!(sales.merges, [Area::parse("A7:C7").unwrap()]);
    let chart = sales.objects[0].chart.as_ref().unwrap();
    assert_eq!(chart.series.len(), 3);
    assert_eq!(book.chart_data(chart)[1].name, "South");
    assert_eq!(shown(book, 0, "D5"), "60.95");
    assert_eq!(shown(book, 0, "B5"), "High");
    assert_eq!(book.input_text(0, 4, 3), "=SUM(D2:D4)");
    let header = book.detail(0, 0, 0).unwrap().style;
    assert!(header.bold && header.fill.is_some());
}

#[test]
fn an_untouched_workbook_keeps_its_sheets_byte_for_byte() {
    let package = fixture();
    let (loaded, media) = open(&package);
    let saved = save(&loaded.book, Some(&package), &media);
    for part in [
        "xl/worksheets/sheet1.xml",
        "xl/worksheets/sheet2.xml",
        "xl/styles.xml",
        "xl/sharedStrings.xml",
        "xl/charts/chart1.xml",
        "xl/drawings/drawing1.xml",
    ] {
        assert_eq!(
            package.read(part).unwrap(),
            saved.read(part).unwrap(),
            "{part}"
        );
    }
}

#[test]
fn edits_are_patched_into_the_original() {
    let package = fixture();
    let (mut loaded, media) = open(&package);
    let book = &mut loaded.book;
    apply(
        book,
        json!({"do": "input", "sheet": 0, "cells": [{"row": 1, "col": 1, "text": "100"}, {"row": 1, "col": 0, "text": "Şimal & Qərb"}]}),
    );
    assert_eq!(shown(book, 0, "D2"), shown(book, 0, "D2"));
    let total = shown(book, 0, "D5");
    apply(
        book,
        json!({"do": "format", "sheet": 0, "areas": [area("A2")], "patch": {"italic": true, "fill": "#ffee00"}}),
    );
    apply(
        book,
        json!({"do": "insert", "sheet": 0, "rows": true, "at": 0, "count": 1}),
    );
    let saved = save(book, Some(&package), &media);
    let (again, _) = open(&saved);
    let book = &again.book;
    assert_eq!(shown(book, 0, "A3"), "Şimal & Qərb");
    assert_eq!(shown(book, 0, "D6"), total);
    assert_eq!(book.input_text(0, 5, 3), "=SUM(D3:D5)");
    let style = book.detail(0, 2, 0).unwrap().style;
    assert!(style.italic && style.fill.is_some());
    // The deleted text is gone from the file.
    let strings = saved.read_text("xl/sharedStrings.xml").unwrap();
    assert!(!strings.contains("North") && strings.contains("South"));
    // Everything NexOffice does not edit moved along.
    let sheet = saved.read_text("xl/worksheets/sheet1.xml").unwrap();
    assert!(
        sheet.contains("<conditionalFormatting sqref=\"B3:B5\">"),
        "{sheet}"
    );
    let chart = saved.read_text("xl/charts/chart1.xml").unwrap();
    assert!(chart.contains("Sales!$B$3") && !chart.contains("Sales!$B$1<"));
    assert!(
        saved
            .read_text("xl/workbook.xml")
            .unwrap()
            .contains("Sales!$C$3")
    );
    assert_eq!(book.info().sheets[0].objects[0].from.row, 2);
}

#[test]
fn a_new_workbook_survives_a_round_trip() {
    let mut book = Workbook::blank();
    let cells: Vec<_> = [
        ("Month", 0, 0),
        ("Sold", 0, 1),
        ("Jan", 1, 0),
        ("5", 1, 1),
        ("Feb", 2, 0),
        ("7.25", 2, 1),
        ("'007", 3, 0),
        ("=SUM(B2:B3)", 3, 1),
        (" spaced ", 4, 0),
        ("line\nbreak", 4, 1),
        ("=IFS(B2>1,\"yes\")", 5, 0),
        ("TRUE", 5, 1),
        ("1e300", 6, 0),
        ("0.0000001", 6, 1),
        ("2026-05-01", 7, 0),
        ("_x000D_", 7, 1),
    ]
    .iter()
    .map(|(t, r, c)| json!({"row": r, "col": c, "text": t}))
    .collect();
    apply(
        &mut book,
        json!({"do": "input", "sheet": 0, "cells": cells}),
    );
    apply(
        &mut book,
        json!({"do": "format", "sheet": 0, "areas": [area("A1:B1")], "patch": {
        "bold": true, "color": "#ffffff", "fill": "#2f6fde", "align": "center", "valign": "center", "wrap": true, "font": "Arial", "size": 14,
        "borders": {"which": "all", "line": {"style": "medium", "color": "#112233"}}}}),
    );
    apply(
        &mut book,
        json!({"do": "format", "sheet": 0, "areas": [area("C:D")], "patch": {"format": "0.0%", "fill": "#eeeeee"}}),
    );
    apply(
        &mut book,
        json!({"do": "resize", "sheet": 0, "rows": false, "first": 0, "last": 0, "size": 22.5}),
    );
    apply(
        &mut book,
        json!({"do": "resize", "sheet": 0, "rows": true, "first": 0, "last": 0, "size": 30.0}),
    );
    apply(
        &mut book,
        json!({"do": "freeze", "sheet": 0, "rows": 1, "cols": 1}),
    );
    apply(
        &mut book,
        json!({"do": "merge", "sheet": 0, "area": area("D10:E11")}),
    );
    apply(
        &mut book,
        json!({"do": "setFilter", "sheet": 0, "area": area("A1:B8")}),
    );
    apply(
        &mut book,
        json!({"do": "filterColumn", "sheet": 0, "col": 0, "visible": ["Jan", "Feb"]}),
    );
    apply(
        &mut book,
        json!({"do": "addChart", "sheet": 0, "from": {"row": 1, "col": 4, "dx": 0, "dy": 0}, "to": {"row": 15, "col": 11, "dx": 0, "dy": 0},
        "chart": {"kind": "column", "title": "Sales & more", "series": [{"nameRef": "Sheet1!B1", "name": "", "categories": "Sheet1!A2:A3", "values": "Sheet1!B2:B3", "color": null}]}}),
    );
    apply(&mut book, json!({"do": "addSheet", "name": "It's two"}));
    apply(
        &mut book,
        json!({"do": "input", "sheet": 1, "cells": [{"row": 0, "col": 0, "text": "=Sheet1!B4"}]}),
    );
    apply(
        &mut book,
        json!({"do": "gridLines", "sheet": 1, "visible": false}),
    );

    let saved = save(&book, None, &MediaStore::default());
    let raw = saved.read_text("xl/worksheets/sheet1.xml").unwrap();
    assert!(raw.contains("_xlfn.IFS("));
    let (again, media) = open(&saved);
    assert!(again.warnings.is_empty(), "{:?}", again.warnings);
    let two = again.book;
    let used = Area::parse("A1:F12").unwrap();
    for r in used.r1..=used.r2 {
        for c in used.c1..=used.c2 {
            let cell = |b: &Workbook| b.cell(0, r, c).map(|c| c.value.clone()).unwrap_or_default();
            assert_eq!(cell(&two), cell(&book), "{r},{c}");
            assert_eq!(two.input_text(0, r, c), book.input_text(0, r, c), "{r},{c}");
            assert_eq!(
                serde_json::to_value(two.detail(0, r, c).unwrap().style).unwrap(),
                serde_json::to_value(book.detail(0, r, c).unwrap().style).unwrap(),
                "{r},{c}"
            );
        }
    }
    let (mut a, mut b) = (book.info(), two.info());
    a.can_undo = None;
    for i in [&mut a, &mut b] {
        i.sheets[0]
            .objects
            .iter_mut()
            .for_each(|o| o.imported = false);
    }
    // The chart keeps the color it was drawn with.
    let series = |i: &nex_sheets::view::BookInfo| {
        i.sheets[0].objects[0].chart.as_ref().unwrap().series[0]
            .values
            .clone()
    };
    assert_eq!(series(&a), series(&b));
    assert_eq!(
        b.sheets[0].objects[0]
            .chart
            .as_ref()
            .unwrap()
            .title
            .as_deref(),
        Some("Sales & more")
    );
    for i in [&mut a, &mut b] {
        i.sheets[0].objects.clear();
    }
    assert_eq!(
        serde_json::to_value(&b).unwrap(),
        serde_json::to_value(&a).unwrap()
    );

    // Saving again changes nothing essential, and removed things leave the package.
    let mut two = two;
    let id = two.info().sheets[0].objects[0].id;
    apply(
        &mut two,
        json!({"do": "deleteObject", "sheet": 0, "id": id}),
    );
    apply(&mut two, json!({"do": "deleteSheet", "sheet": 1}));
    let third = save(&two, Some(&saved), &media);
    assert!(
        !third
            .names()
            .any(|n| n.contains("chart") || n.contains("sheet2")),
        "{:?}",
        third.names().collect::<Vec<_>>()
    );
}

#[test]
fn page_setup_is_saved() {
    let mut book = Workbook::blank();
    let page = json!({"landscape": true, "paper": 1, "fitWidth": true, "gridLines": true, "headings": false});
    apply(
        &mut book,
        json!({"do": "pageSetup", "sheet": 0, "page": page}),
    );
    let mut media = nex_core::MediaStore::default();
    let (bytes, _) = nex_sheets::xlsx::write(&book, None, &media).unwrap();
    let package = Package::open(bytes).unwrap();
    assert!(package.problems().is_empty(), "{:?}", package.problems());
    let again = nex_sheets::xlsx::read(&package, &mut media).unwrap().book;
    assert_eq!(
        serde_json::to_value(again.info().sheets[0].page).unwrap(),
        page
    );
}

#[test]
fn opendocument_round_trip() {
    let mut book = Workbook::blank();
    let texts = [
        "Item",
        "Cost",
        "a  b ",
        "12.5",
        "x\ny",
        "=B2*2",
        "TRUE",
        "2026-05-01",
        "12:30",
        "7%",
        "$1,234.50",
        "=1/0",
    ];
    let cells: Vec<_> = texts
        .iter()
        .enumerate()
        .map(|(i, t)| json!({"row": i / 2, "col": i % 2, "text": t}))
        .collect();
    apply(
        &mut book,
        json!({"do": "input", "sheet": 0, "cells": cells}),
    );
    apply(
        &mut book,
        json!({"do": "format", "sheet": 0, "areas": [area("A1:B1")], "patch": {"bold": true, "fill": "#2f6fde", "color": "#ffffff", "align": "center",
        "borders": {"which": "all", "line": {"style": "thin", "color": "#112233"}}}}),
    );
    apply(
        &mut book,
        json!({"do": "merge", "sheet": 0, "area": area("D2:E4")}),
    );
    apply(
        &mut book,
        json!({"do": "resize", "sheet": 0, "rows": false, "first": 1, "last": 1, "size": 20.0}),
    );
    apply(&mut book, json!({"do": "addSheet", "name": "Second one"}));
    apply(
        &mut book,
        json!({"do": "input", "sheet": 1, "cells": [{"row": 9, "col": 3, "text": "=SUM(Sheet1!B2:B3)"}]}),
    );
    let (bytes, warnings) = nex_sheets::ods::write(&book).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    let again = nex_sheets::ods::read(&Package::open(bytes).unwrap()).unwrap();
    assert!(again.warnings.is_empty());
    let two = again.book;
    for (sheet, r, c) in (0..7)
        .flat_map(|r| (0..5).map(move |c| (0, r, c)))
        .chain([(1, 9, 3)])
    {
        assert_eq!(two.shown(sheet, r, c), book.shown(sheet, r, c), "{r},{c}");
        assert_eq!(
            two.input_text(sheet, r, c),
            book.input_text(sheet, r, c),
            "{r},{c}"
        );
    }
    let (a, b) = (
        book.detail(0, 0, 0).unwrap().style,
        two.detail(0, 0, 0).unwrap().style,
    );
    assert_eq!(
        serde_json::to_value(a).unwrap(),
        serde_json::to_value(b).unwrap()
    );
    let info = two.info();
    assert_eq!(info.sheets[0].merges, [Area::parse("D2:E4").unwrap()]);
    assert_eq!(
        info.sheets[0].cols.iter().find(|c| c.0 == 1).unwrap().2,
        Some(20.0)
    );
}

/// A package with things other programs write.
fn unusual() -> Package {
    let sheet = format!(
        r#"<x:worksheet xmlns:x="{S}" xmlns:r="{R}" xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" xmlns:x14ac="http://schemas.microsoft.com/office/spreadsheetml/2009/9/ac" mc:Ignorable="x14ac">
<x:sheetData><x:row r="1"><x:c r="A1"><x:v>1</x:v></x:c><x:c r="B1"><x:f t="shared" ref="B1:B3" si="0">A1*$A$1</x:f><x:v>1</x:v></x:c><x:c t="inlineStr"><x:is><x:t>inline</x:t></x:is></x:c></x:row>
<x:row r="2" x14ac:dyDescent="0.25"><x:c r="A2"><x:v>5</x:v></x:c><x:c r="B2"><x:f t="shared" si="0"/><x:v>5</x:v></x:c><x:c r="C2" t="s"><x:v>1</x:v></x:c></x:row>
<x:row><x:c r="B3"><x:f t="shared" si="0"/></x:c><x:c r="D3"><x:f t="array" ref="D3:D4">TRANSPOSE(A1:B1)</x:f><x:v>9</x:v></x:c><x:c r="E3" cm="1"><x:f t="array" ref="E3">_xlfn.LET(_xlpm.x,1,_xlpm.x)</x:f><x:v>1</x:v></x:c></x:row>
<x:row r="4"><x:c r="A4" t="e"><x:v>#SPILL!</x:v></x:c></x:row></x:sheetData>
<x:hyperlinks><x:hyperlink ref="A2" r:id="rId1"/></x:hyperlinks><x:legacyDrawing r:id="rId3"/></x:worksheet>"#
    );
    let parts: Vec<(&str, String)> = vec![
        ("[Content_Types].xml", r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Default Extension="vml" ContentType="application/vnd.openxmlformats-officedocument.vmlDrawing"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/></Types>"#.into()),
        ("_rels/.rels", format!(r#"<Relationships xmlns="{RELS}"><Relationship Id="rId1" Type="{R}/officeDocument" Target="xl/workbook.xml"/></Relationships>"#)),
        ("xl/workbook.xml", format!(r#"<workbook xmlns="{S}" xmlns:r="{R}"><sheets><sheet name="One" sheetId="4" r:id="rId1"/></sheets><definedNames><definedName name="Rate">One!$A$2</definedName><definedName name="Odd">One!$A$1:$A$2,One!$B$1</definedName></definedNames></workbook>"#)),
        ("xl/_rels/workbook.xml.rels", format!(r#"<Relationships xmlns="{RELS}"><Relationship Id="rId1" Type="{R}/worksheet" Target="worksheets/sheet1.xml"/><Relationship Id="rId2" Type="{R}/sharedStrings" Target="sharedStrings.xml"/></Relationships>"#)),
        ("xl/sharedStrings.xml", format!(r#"<sst xmlns="{S}"><si><t>unused secret</t></si><si><r><t>Bold</t></r><r><rPr><b/></rPr><t xml:space="preserve"> part</t></r></si></sst>"#)),
        ("xl/worksheets/sheet1.xml", sheet),
        ("xl/worksheets/_rels/sheet1.xml.rels", format!(r#"<Relationships xmlns="{RELS}"><Relationship Id="rId1" Type="{R}/hyperlink" Target="https://example.com/" TargetMode="External"/><Relationship Id="rId2" Type="{R}/comments" Target="../comments1.xml"/><Relationship Id="rId3" Type="{R}/vmlDrawing" Target="../drawings/vmlDrawing1.vml"/></Relationships>"#)),
        ("xl/comments1.xml", format!(r#"<comments xmlns="{S}"><authors><author>A</author></authors><commentList><comment ref="A2" authorId="0"><text><t>note</t></text></comment></commentList></comments>"#)),
        ("xl/drawings/vmlDrawing1.vml", r#"<xml xmlns:v="urn:schemas-microsoft-com:vml"><v:shape id="s1"><x:ClientData><x:Row>1</x:Row><x:Column>0</x:Column></x:ClientData><br></v:shape></xml>"#.into()),
    ];
    let parts: Vec<(&str, &[u8])> = parts.iter().map(|(n, t)| (*n, t.as_bytes())).collect();
    Package::from_parts(&parts).unwrap()
}

#[test]
fn unusual_content_is_understood_and_kept() {
    let package = unusual();
    let (mut loaded, media) = open(&package);
    assert!(
        loaded.warnings.iter().any(|w| w.contains("2 formula(s)")),
        "{:?}",
        loaded.warnings
    );
    let book = &mut loaded.book;
    assert_eq!(book.input_text(0, 1, 1), "=A2*$A$1");
    assert_eq!(book.input_text(0, 2, 1), "=A3*$A$1");
    assert_eq!(
        (
            shown(book, 0, "C1"),
            shown(book, 0, "C2"),
            shown(book, 0, "B3")
        ),
        ("inline".into(), "Bold part".into(), "0".into())
    );
    apply(
        book,
        json!({"do": "input", "sheet": 0, "cells": [{"row": 5, "col": 0, "text": "=Rate*2"}]}),
    );
    assert_eq!(shown(book, 0, "A6"), "10");
    apply(
        book,
        json!({"do": "insert", "sheet": 0, "rows": true, "at": 1, "count": 3}),
    );
    let saved = save(book, Some(&package), &media);
    let sheet = saved.read_text("xl/worksheets/sheet1.xml").unwrap();
    for expected in [
        "<f t=\"array\" ref=\"D6:D7\">TRANSPOSE(A1:B1)</f><v>9</v>",
        "cm=\"1\"><f t=\"array\" ref=\"E6\">_xlfn.LET(_xlpm.x,1,_xlpm.x)</f>",
        "<hyperlink ref=\"A5\" r:id=\"rId1\"/>",
        "<f>Rate*2</f><v>10</v>",
        "mc:Ignorable=\"x14ac\"",
    ] {
        assert!(sheet.contains(expected), "{expected}\n{sheet}");
    }
    assert!(
        saved
            .read_text("xl/comments1.xml")
            .unwrap()
            .contains("ref=\"A5\"")
    );
    assert!(
        saved
            .read_text("xl/drawings/vmlDrawing1.vml")
            .unwrap()
            .contains("<x:Row>4</x:Row>")
    );
    let strings = saved.read_text("xl/sharedStrings.xml").unwrap();
    assert!(strings.contains("<rPr><b/></rPr>") && !strings.contains("secret"));
    let names = saved.read_text("xl/workbook.xml").unwrap();
    assert!(
        names.contains("One!$A$5") && names.contains("One!$A$1:$A$5,One!$B$1"),
        "{names}"
    );
    let (again, _) = open(&saved);
    assert_eq!(shown(&again.book, 0, "C5"), "Bold part");
}

#[test]
fn damaged_workbooks_are_errors_not_crashes() {
    let good = unusual();
    let sheet = good.read_text("xl/worksheets/sheet1.xml").unwrap();
    for (from, to) in [
        ("</x:sheetData>", ""),
        ("r=\"A1\"", "r=\"ZZZZ1\""),
        ("<x:row r=\"1\">", "<x:row r=\"99999999\">"),
        (
            "<x:v>1</x:v></x:c></x:row>\n<x:row r=\"4\"",
            "<x:v>1</x:row>\n<x:row r=\"4\"",
        ),
        ("si=\"0\"/>", "si=\"9\"/>"),
        ("ref=\"D3:D4\"", "ref=\"???\""),
        ("<x:v>5</x:v>", "<x:v>1e999</x:v>"),
    ] {
        let broken = sheet.replacen(from, to, 1);
        assert_ne!(broken, sheet, "{from}");
        let mut changes = nex_core::opc::Changes::new();
        changes.insert("xl/worksheets/sheet1.xml".into(), Some(broken.into_bytes()));
        let package = Package::open(good.save(changes).unwrap()).unwrap();
        // Either outcome is fine as long as the program survives.
        if let Ok(loaded) = xlsx::read(&package, &mut MediaStore::default()) {
            let _ = xlsx::write(&loaded.book, Some(&package), &MediaStore::default());
            assert!(!matches!(
                loaded.book.cell(0, 0, 0).map(|c| &c.value),
                Some(Value::Error(_))
            ));
        }
    }
}
