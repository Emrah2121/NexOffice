//! Measures opening, editing and saving a large workbook. `cargo run --release --example measure`

#![allow(clippy::unwrap_used, reason = "test code")]

use std::time::Instant;

use nex_core::{MediaStore, Package};
use nex_sheets::{Area, Edit, Workbook, xlsx};
use serde_json::json;

fn main() {
    let (rows, cols) = (100_000u32, 10u32);
    let mut book = Workbook::blank();
    let time = |name: &str, start: Instant| {
        println!(
            "{name:<28}{:>8.0} ms",
            start.elapsed().as_secs_f64() * 1000.0
        )
    };
    let cells: Vec<_> = (0..rows)
        .flat_map(|r| (0..cols).map(move |c| (r, c)))
        .map(|(r, c)| {
            let text = match c {
                0 => format!("Name {}", r % 5000),
                9 => format!("=SUM(B{0}:I{0})", r + 1),
                _ => format!("{}", (r * 7 + c) % 1000),
            };
            json!({"row": r, "col": c, "text": text})
        })
        .collect();
    let edit: Edit =
        serde_json::from_value(json!({"do": "input", "sheet": 0, "cells": cells})).expect("edit");
    let start = Instant::now();
    book.apply(edit).expect("apply");
    time("enter 1,000,000 cells", start);

    let start = Instant::now();
    let (bytes, _) = xlsx::write(&book, None, &MediaStore::default()).expect("write");
    time("save", start);
    println!("{:<28}{:>8.1} MB", "file size", bytes.len() as f64 / 1e6);
    drop(book);

    let start = Instant::now();
    let package = Package::open(bytes).expect("open");
    let mut book = xlsx::read(&package, &mut MediaStore::default())
        .expect("read")
        .book;
    time("open", start);

    for (name, edit) in [
        (
            "first edit",
            json!({"do": "input", "sheet": 0, "cells": [{"row": 5, "col": 1, "text": "42"}]}),
        ),
        (
            "second edit",
            json!({"do": "input", "sheet": 0, "cells": [{"row": 5, "col": 1, "text": "43"}]}),
        ),
        (
            "insert a row",
            json!({"do": "insert", "sheet": 0, "rows": true, "at": 10, "count": 1}),
        ),
        (
            "sort",
            json!({"do": "sort", "sheet": 0, "area": {"r1": 0, "c1": 0, "r2": rows, "c2": 9}, "keys": [{"col": 1}], "header": false}),
        ),
    ] {
        let edit: Edit = serde_json::from_value(edit).expect("edit");
        let start = Instant::now();
        book.apply(edit).expect("apply");
        time(name, start);
    }
    let start = Instant::now();
    for i in 0..100 {
        let _ = book.window(0, Area::new(i * 900, 0, i * 900 + 60, 25), 0);
    }
    time("100 visible windows", start);
}
