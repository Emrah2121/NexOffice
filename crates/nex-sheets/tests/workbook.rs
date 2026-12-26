//! Calculation, editing and undo through the public interface.

#![allow(clippy::unwrap_used, reason = "test code")]

use nex_sheets::value::{ErrorKind, Value};
use nex_sheets::{Area, Edit, Workbook};
use serde_json::json;

fn edit(book: &mut Workbook, edit: serde_json::Value) -> nex_sheets::Applied {
    let edit: Edit = serde_json::from_value(edit).unwrap();
    book.apply(edit).unwrap()
}

fn refuse(book: &mut Workbook, edit: serde_json::Value) -> String {
    let edit: Edit = serde_json::from_value(edit).unwrap();
    book.apply(edit).unwrap_err().to_string()
}

/// Types into cells given as `A1`.
fn type_in(book: &mut Workbook, cells: &[(&str, &str)]) {
    let cells: Vec<_> = cells
        .iter()
        .map(|(at, text)| {
            let a = Area::parse(at).unwrap();
            json!({"row": a.r1, "col": a.c1, "text": text})
        })
        .collect();
    edit(book, json!({"do": "input", "sheet": 0, "cells": cells}));
}

fn shown_on(book: &Workbook, sheet: usize, at: &str) -> String {
    let a = Area::parse(at).unwrap();
    book.shown(sheet, a.r1, a.c1)
}

fn shown(book: &Workbook, at: &str) -> String {
    shown_on(book, 0, at)
}

fn input(book: &Workbook, at: &str) -> String {
    let a = Area::parse(at).unwrap();
    book.input_text(0, a.r1, a.c1)
}

fn area(text: &str) -> serde_json::Value {
    serde_json::to_value(Area::parse(text).unwrap()).unwrap()
}

/// Calculates one formula next to a small table.
fn calc(formula: &str) -> String {
    let mut book = Workbook::blank();
    type_in(
        &mut book,
        &[
            ("A1", "Name"),
            ("B1", "Qty"),
            ("C1", "Price"),
            ("A2", "apple"),
            ("B2", "10"),
            ("C2", "1.5"),
            ("A3", "Banana"),
            ("B3", "20"),
            ("C3", "0.5"),
            ("A4", "cherry"),
            ("B4", "30"),
            ("C4", "4"),
            ("A5", "apple"),
            ("B5", "5"),
            ("C5", "2"),
            ("E1", "text"),
            ("E2", "TRUE"),
            ("H9", formula),
        ],
    );
    shown(&book, "H9")
}

#[test]
fn rows_grow_with_their_text() {
    let mut book = Workbook::blank();
    edit(
        &mut book,
        json!({"do": "input", "sheet": 0, "cells": [{"row": 1, "col": 0, "text": "A long sentence that needs several lines"}]}),
    );
    assert!(book.info().sheets[0].rows.is_empty());
    let area = json!({"r1": 1, "c1": 0, "r2": 1, "c2": 0});
    edit(
        &mut book,
        json!({"do": "format", "sheet": 0, "areas": [area], "patch": {"wrap": true}}),
    );
    let tall = book.info().sheets[0].rows[0].2.unwrap();
    assert!((60.0..=90.0).contains(&tall), "{tall}");
    edit(
        &mut book,
        json!({"do": "format", "sheet": 0, "areas": [area], "patch": {"wrap": false}}),
    );
    assert!(book.info().sheets[0].rows.is_empty());
}

#[test]
fn functions_give_the_results_people_know_from_excel() {
    for (formula, result) in [
        ("=1+2*3^2", "19"),
        ("=-2^2", "4"),
        ("=0.1+0.2", "0.3"),
        ("=0.3-0.2-0.1", "0"),
        ("=50%*8", "4"),
        ("=\"a\"&1&TRUE", "a1TRUE"),
        ("=1/0", "#DIV/0!"),
        ("=\"3\"+4", "7"),
        ("=\"x\"+4", "#VALUE!"),
        ("=\"A\"=\"a\"", "TRUE"),
        ("=SUM(B2:B5)", "65"),
        ("=SUM(B:B)", "65"),
        ("=SUM(B2,B3,100)", "130"),
        ("=AVERAGE(B2:B5)", "16.25"),
        ("=MIN(B2:B5)", "5"),
        ("=MAX(B1:B5)", "30"),
        ("=COUNT(A1:C5)", "8"),
        ("=COUNTA(A1:C5)", "15"),
        ("=COUNTBLANK(A1:D5)", "5"),
        ("=IF(B2>5,\"big\",\"small\")", "big"),
        ("=IF(B2>50,\"big\")", "FALSE"),
        ("=ROUND(2.675,2)", "2.68"),
        ("=ROUND(-2.5,0)", "-3"),
        ("=ROUNDUP(2.1,0)", "3"),
        ("=ROUNDDOWN(-2.9,0)", "-2"),
        ("=SUMIF(A2:A5,\"apple\",B2:B5)", "15"),
        ("=SUMIF(B2:B5,\">=20\")", "50"),
        ("=COUNTIF(A2:A5,\"*an*\")", "1"),
        ("=COUNTIF(A2:A5,\"<>apple\")", "2"),
        ("=SUMIFS(B2:B5,A2:A5,\"apple\",C2:C5,\">1.6\")", "5"),
        ("=AVERAGEIF(A2:A5,\"apple\",B2:B5)", "7.5"),
        ("=VLOOKUP(\"banana\",A2:C5,3,FALSE)", "0.5"),
        ("=VLOOKUP(\"nothing\",A2:C5,3,FALSE)", "#N/A"),
        ("=INDEX(A2:C5,3,2)", "30"),
        ("=SUM(INDEX(A2:C5,0,2))", "65"),
        ("=MATCH(30,B2:B5,0)", "3"),
        ("=INDEX(A2:A5,MATCH(20,B2:B5,0))", "Banana"),
        ("=XLOOKUP(\"cherry\",A2:A5,B2:B5)", "30"),
        ("=XLOOKUP(\"kiwi\",A2:A5,B2:B5,\"none\")", "none"),
        ("=SUMPRODUCT(B2:B5,C2:C5)", "155"),
        ("=SUMPRODUCT((A2:A5=\"apple\")*B2:B5)", "15"),
        ("=IFERROR(1/0,\"oops\")", "oops"),
        ("=AND(TRUE,B2=10)", "TRUE"),
        ("=OR(FALSE,B2=11)", "FALSE"),
        (
            "=LEFT(\"hello\",2)&RIGHT(\"hello\",1)&MID(\"hello\",2,3)",
            "heoell",
        ),
        ("=UPPER(\"şəki\")", "ŞƏKI"),
        ("=TRIM(\"  a   b \")", "a b"),
        ("=SUBSTITUTE(\"a-b-c\",\"-\",\"+\",2)", "a-b+c"),
        ("=TEXT(1234.5,\"#,##0.00\")", "1,234.50"),
        ("=TEXT(DATE(2026,2,3),\"yyyy-mm-dd\")", "2026-02-03"),
        (
            "=TEXTJOIN(\", \",TRUE,A2:A5)",
            "apple, Banana, cherry, apple",
        ),
        ("=YEAR(DATE(2026,14,1))", "2027"),
        ("=DATEDIF(DATE(2020,1,15),DATE(2026,1,14),\"Y\")", "5"),
        ("=WEEKDAY(DATE(2026,12,26))", "7"),
        ("=NETWORKDAYS(DATE(2026,12,21),DATE(2026,12,31))", "9"),
        ("=ROUND(PMT(0.05/12,360,200000),2)", "-1073.64"),
        ("=MEDIAN(B2:B5)", "15"),
        ("=ROUND(STDEV(B2:B5),4)", "11.0868"),
        ("=LARGE(B2:B5,2)", "20"),
        ("=RANK(20,B2:B5)", "2"),
        ("=MOD(-3,5)", "2"),
        ("=SUBTOTAL(9,B2:B5)", "65"),
        ("=ROW(C7)+COLUMN(C7)", "10"),
        ("=CHOOSE(2,\"a\",\"b\")", "b"),
        ("=SWITCH(3,1,\"x\",3,\"y\",\"z\")", "y"),
        ("=ISBLANK(D1)", "TRUE"),
        ("=D1", "0"),
        ("=E1*2", "#VALUE!"),
        ("=SUM(E1:E2)", "0"),
        ("=Nonsense!A1", "#REF!"),
    ] {
        assert_eq!(calc(formula), result, "{formula}");
    }
}

#[test]
fn entries_with_mistakes_are_refused_and_change_nothing() {
    let mut book = Workbook::blank();
    type_in(&mut book, &[("A1", "5")]);
    for text in ["=SUM(", "=1+", "=OFFSET(A1,1,1)", "=IF(1)"] {
        let e = refuse(
            &mut book,
            json!({"do": "input", "sheet": 0, "cells": [{"row": 0, "col": 0, "text": text}]}),
        );
        assert!(!e.is_empty());
        assert_eq!(shown(&book, "A1"), "5", "{text}");
    }
    type_in(&mut book, &[("A1", "=SUMM(1)")]);
    assert_eq!(shown(&book, "A1"), "#NAME?");
}

#[test]
fn chains_recalculate_and_circles_are_reported() {
    let mut book = Workbook::blank();
    type_in(
        &mut book,
        &[
            ("A1", "1"),
            ("A2", "=A1+1"),
            ("A3", "=A2+1"),
            ("B1", "=SUM(A1:A3)"),
        ],
    );
    assert_eq!(shown(&book, "B1"), "6");
    type_in(&mut book, &[("A1", "10")]);
    assert_eq!(shown(&book, "B1"), "33");
    let result = edit(
        &mut book,
        json!({"do": "input", "sheet": 0, "cells": [{"row": 0, "col": 0, "text": "=B1"}]}),
    );
    assert!(result.circular);
    book.undo().unwrap();
    assert_eq!(
        (shown(&book, "A1"), shown(&book, "B1")),
        ("10".into(), "33".into())
    );
    type_in(&mut book, &[("A1", "2")]);
    assert_eq!(shown(&book, "B1"), "9");
}

#[test]
fn a_very_long_chain_does_not_overflow() {
    let mut book = Workbook::blank();
    let cells: Vec<_> = (0..50_000u32)
        .map(|r| json!({"row": r, "col": 0, "text": if r == 0 { "1".into() } else { format!("=A{r}+1") }}))
        .collect();
    edit(
        &mut book,
        json!({"do": "input", "sheet": 0, "cells": cells}),
    );
    assert_eq!(shown(&book, "A50000"), "50000");
    type_in(&mut book, &[("A1", "2")]);
    assert_eq!(shown(&book, "A50000"), "50001");
}

#[test]
fn rows_and_columns_move_everything_that_refers_to_them() {
    let mut book = Workbook::blank();
    type_in(
        &mut book,
        &[
            ("A1", "1"),
            ("A2", "2"),
            ("A3", "3"),
            ("C1", "=SUM(A1:A3)"),
            ("C2", "=A3*2"),
        ],
    );
    edit(&mut book, json!({"do": "addSheet", "name": "Other"}));
    edit(
        &mut book,
        json!({"do": "input", "sheet": 1, "cells": [{"row": 0, "col": 0, "text": "=Sheet1!A3"}]}),
    );
    edit(
        &mut book,
        json!({"do": "insert", "sheet": 0, "rows": true, "at": 1, "count": 2}),
    );
    assert_eq!(input(&book, "C1"), "=SUM(A1:A5)");
    assert_eq!(input(&book, "C4"), "=A5*2");
    assert_eq!(book.input_text(1, 0, 0), "=Sheet1!A5");
    edit(
        &mut book,
        json!({"do": "insert", "sheet": 0, "rows": false, "at": 0, "count": 1}),
    );
    assert_eq!(input(&book, "D1"), "=SUM(B1:B5)");
    edit(
        &mut book,
        json!({"do": "delete", "sheet": 0, "rows": true, "at": 4, "count": 1}),
    );
    assert_eq!(input(&book, "D4"), "=#REF!*2");
    assert_eq!(shown_on(&book, 1, "A1"), "#REF!");
    assert_eq!(shown(&book, "D1"), "3");
    for _ in 0..3 {
        book.undo().unwrap();
    }
    assert_eq!(
        (
            input(&book, "C2").as_str(),
            shown_on(&book, 1, "A1").as_str()
        ),
        ("=A3*2", "3")
    );
    book.redo().unwrap();
    assert_eq!(input(&book, "C4"), "=A5*2");
}

#[test]
fn copy_cut_and_fill() {
    let mut book = Workbook::blank();
    type_in(
        &mut book,
        &[
            ("A1", "1"),
            ("A2", "2"),
            ("B1", "=A1*10"),
            ("D1", "=B1+$A$1"),
        ],
    );
    let paste = |at: (u32, u32), from: &str, mode: &str, cut: bool| json!({"do": "paste", "sheet": 0, "row": at.0, "col": at.1, "fromSheet": 0, "from": area(from), "mode": mode, "cut": cut});
    edit(&mut book, paste((1, 1), "B1", "all", false));
    assert_eq!(
        (input(&book, "B2"), shown(&book, "B2")),
        ("=A2*10".into(), "20".into())
    );
    edit(&mut book, paste((4, 1), "B2", "values", false));
    assert_eq!(input(&book, "B5"), "20");
    edit(&mut book, paste((9, 5), "B1", "all", true));
    assert_eq!(
        (input(&book, "F10"), input(&book, "D1"), input(&book, "B1")),
        ("=A1*10".into(), "=F10+$A$1".into(), String::new())
    );

    edit(
        &mut book,
        json!({"do": "fill", "sheet": 0, "from": area("A1:A2"), "to": area("A1:A6")}),
    );
    assert_eq!(shown(&book, "A6"), "6");
    type_in(
        &mut book,
        &[
            ("H1", "Mon"),
            ("I1", "Item 9"),
            ("J1", "2026-01-31"),
            ("K1", "=J1+1"),
            ("L1", "x"),
            ("M1", "0.1"),
            ("M2", "0.2"),
        ],
    );
    for col in ["H", "I", "J", "K", "L"] {
        edit(
            &mut book,
            json!({"do": "fill", "sheet": 0, "from": area(&format!("{col}1")), "to": area(&format!("{col}1:{col}3"))}),
        );
    }
    edit(
        &mut book,
        json!({"do": "fill", "sheet": 0, "from": area("M1:M2"), "to": area("M1:M7")}),
    );
    assert_eq!(shown(&book, "H3"), "Wed");
    assert_eq!(shown(&book, "I3"), "Item 11");
    assert_eq!(shown(&book, "J3"), "2026-02-02");
    assert_eq!(input(&book, "K3"), "=J3+1");
    assert_eq!(shown(&book, "L3"), "x");
    assert_eq!(shown(&book, "M7"), "0.7");
}

#[test]
fn sorting_and_filtering() {
    let mut book = Workbook::blank();
    type_in(
        &mut book,
        &[
            ("A1", "Name"),
            ("B1", "N"),
            ("C1", "Double"),
            ("A2", "b"),
            ("B2", "3"),
            ("C2", "=B2*2"),
            ("A3", "a"),
            ("B3", "1"),
            ("C3", "=B3*2"),
            ("A5", "c"),
            ("B5", "2"),
            ("C5", "=B5*2"),
            ("E1", "=SUBTOTAL(9,B2:B5)"),
        ],
    );
    edit(
        &mut book,
        json!({"do": "sort", "sheet": 0, "area": area("A1:C5"), "keys": [{"col": 1, "descending": true}], "header": true}),
    );
    assert_eq!(
        ["A2", "A3", "A4", "A5"].map(|c| shown(&book, c)),
        ["b", "c", "a", ""]
    );
    assert_eq!(
        (input(&book, "C3"), shown(&book, "C3")),
        ("=B3*2".into(), "4".into())
    );
    edit(
        &mut book,
        json!({"do": "setFilter", "sheet": 0, "area": area("A1:C4")}),
    );
    assert_eq!(book.filter_values(0, 0).len(), 3);
    edit(
        &mut book,
        json!({"do": "filterColumn", "sheet": 0, "col": 0, "visible": ["a", "B"]}),
    );
    assert!(book.info().sheets[0].rows.contains(&(2, 2, None, true)));
    assert_eq!(shown(&book, "E1"), "4");
    edit(
        &mut book,
        json!({"do": "setFilter", "sheet": 0, "area": null}),
    );
    assert!(book.info().sheets[0].rows.is_empty());
    assert_eq!(shown(&book, "E1"), "6");
}

#[test]
fn sheets_can_be_managed() {
    let mut book = Workbook::blank();
    type_in(&mut book, &[("A1", "7")]);
    edit(&mut book, json!({"do": "addSheet"}));
    edit(
        &mut book,
        json!({"do": "input", "sheet": 1, "cells": [{"row": 0, "col": 0, "text": "=Sheet1!A1"}]}),
    );
    edit(
        &mut book,
        json!({"do": "renameSheet", "sheet": 0, "name": "My data"}),
    );
    assert_eq!(book.input_text(1, 0, 0), "='My data'!A1");
    assert!(
        refuse(
            &mut book,
            json!({"do": "renameSheet", "sheet": 1, "name": "MY DATA"})
        )
        .contains("already")
    );
    assert!(
        !refuse(
            &mut book,
            json!({"do": "renameSheet", "sheet": 1, "name": "a/b"})
        )
        .is_empty()
    );
    edit(&mut book, json!({"do": "duplicateSheet", "sheet": 0}));
    assert_eq!(book.info().sheets.len(), 3);
    assert_eq!(shown_on(&book, 1, "A1"), "7");
    edit(&mut book, json!({"do": "moveSheet", "sheet": 2, "to": 0}));
    assert_eq!(shown_on(&book, 0, "A1"), "7");
    edit(&mut book, json!({"do": "deleteSheet", "sheet": 1}));
    assert_eq!(shown_on(&book, 0, "A1"), "#REF!");
    edit(&mut book, json!({"do": "deleteSheet", "sheet": 0}));
    assert!(refuse(&mut book, json!({"do": "deleteSheet", "sheet": 0})).contains("at least one"));
}

#[test]
fn formatting_merging_and_whole_columns() {
    let mut book = Workbook::blank();
    type_in(&mut book, &[("A1", "1234.5"), ("B2", "x"), ("B3", "y")]);
    edit(
        &mut book,
        json!({"do": "format", "sheet": 0, "areas": [area("A:A")], "patch": {"format": "#,##0.00", "bold": true}}),
    );
    assert_eq!(shown(&book, "A1"), "1,234.50");
    type_in(&mut book, &[("A9", "2")]);
    assert_eq!(shown(&book, "A9"), "2.00");
    assert!(book.detail(0, 500, 0).unwrap().style.bold);
    edit(
        &mut book,
        json!({"do": "format", "sheet": 0, "areas": [area("B2:C3")], "patch": {"borders": {"which": "outer", "line": {"style": "thin", "color": "#000000"}}}}),
    );
    let b2 = book.detail(0, 1, 1).unwrap().style.borders;
    assert_eq!(b2.map(|b| b.is_some()), [true, false, false, true]);
    edit(
        &mut book,
        json!({"do": "merge", "sheet": 0, "area": area("B2:C3")}),
    );
    assert_eq!(
        (shown(&book, "B2"), shown(&book, "B3")),
        ("x".into(), String::new())
    );
    edit(
        &mut book,
        json!({"do": "input", "sheet": 0, "cells": [{"row": 2, "col": 2, "text": "z"}]}),
    );
    assert_eq!(shown(&book, "B2"), "z");
    let steps = book.info().can_undo;
    assert_eq!(steps.as_deref(), Some("Typing"));
}

#[test]
fn text_find_and_statistics() {
    let mut book = Workbook::blank();
    edit(
        &mut book,
        json!({"do": "pasteText", "sheet": 0, "row": 0, "col": 0, "text": "Red\t10\r\nbored\t20\r\n=broken(\t\"two\nlines\"\r\n"}),
    );
    assert_eq!(shown(&book, "B3"), "two\nlines");
    assert_eq!(book.cell(0, 2, 0).unwrap().value, Value::text("=broken("));
    assert_eq!(input(&book, "A3"), "'=broken(");
    assert_eq!(book.find(0, "red", false, false), [(0, 0), (1, 0)]);
    assert_eq!(book.find(0, "red", true, false), [(1, 0)]);
    let done = edit(
        &mut book,
        json!({"do": "replace", "sheet": 0, "find": "RED", "with": "blue", "matchCase": false, "whole": false}),
    );
    assert_eq!((done.count, shown(&book, "A2")), (Some(2), "boblue".into()));
    let stats = book.stats(
        0,
        &[Area::parse("A1:B2").unwrap(), Area::parse("B2:B9").unwrap()],
    );
    assert_eq!(
        (stats.filled, stats.numbers, stats.sum, stats.min, stats.max),
        (5, 2, 30.0, 10.0, 20.0)
    );
    assert_eq!(
        book.copy_text(0, Area::parse("A1:B1").unwrap()),
        "blue\t10\r\n"
    );
    assert_eq!(book.edge(0, 0, 1, 1, 0), (2, 1));
    assert_eq!(book.region(0, 1, 1), Area::parse("A1:B3").unwrap());
}

#[test]
fn error_values_show_their_names() {
    let mut book = Workbook::blank();
    type_in(
        &mut book,
        &[("A1", "#N/A"), ("A2", "=A1+1"), ("A3", "=ISNA(A2)")],
    );
    assert_eq!(
        book.cell(0, 1, 0).unwrap().value,
        Value::Error(ErrorKind::Na)
    );
    assert_eq!(shown(&book, "A3"), "TRUE");
}
