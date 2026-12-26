//! Macros are never run, but a macro-enabled file must come back with them unchanged.
#![allow(clippy::unwrap_used, reason = "test code")]

use nex_core::opc::Changes;
use nex_core::{FileFormat, MediaStore, Package};

const PROJECT: &[u8] = b"\xD0\xCF\x11\xE0 not a real macro project \x00\x01\x02";
const KIND: &str = "http://schemas.microsoft.com/office/2006/relationships/vbaProject";

/// Turns an ordinary file into one with macros, as Office stores them.
fn with_macros(bytes: &[u8], main: &str, folder: &str, plain: &str, enabled: &str) -> Package {
    let package = Package::open(bytes.to_vec()).unwrap();
    let rels_name = nex_core::opc::rels_name(main);
    let mut rels = package.relationships(main).unwrap();
    rels.ensure_type(KIND.into(), "vbaProject.bin", false);
    let mut types = package.content_types().unwrap();
    types.ensure_default("bin", "application/vnd.ms-office.vbaProject");
    let types = types.to_xml();
    assert!(types.contains(plain));
    let mut changes = Changes::new();
    changes.insert(rels_name, Some(rels.to_xml().into_bytes()));
    changes.insert(
        "[Content_Types].xml".into(),
        Some(types.replace(plain, enabled).into_bytes()),
    );
    changes.insert(format!("{folder}/vbaProject.bin"), Some(PROJECT.to_vec()));
    let saved = package.save(changes).unwrap();
    Package::open(saved).unwrap()
}

fn check(saved: Vec<u8>, format: FileFormat, main: &str, folder: &str, enabled: &str) {
    format.validate(&saved).unwrap();
    let package = Package::open(saved).unwrap();
    assert_eq!(package.problems(), Vec::<String>::new());
    assert_eq!(
        package.read(&format!("{folder}/vbaProject.bin")).unwrap(),
        PROJECT
    );
    assert_eq!(
        package.content_types().unwrap().of(main).unwrap(),
        enabled,
        "still marked as a file with macros"
    );
    assert!(
        package
            .relationships(main)
            .unwrap()
            .of_kind("vbaProject")
            .is_some()
    );
}

#[test]
fn documents_keep_macros() {
    let (main, plain, enabled) = (
        "word/document.xml",
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml",
        "application/vnd.ms-word.document.macroEnabled.main+xml",
    );
    let bytes = include_bytes!("../../../tests/fixtures/wps-report.docx");
    let package = with_macros(bytes, main, "word", plain, enabled);
    let mut media = MediaStore::default();
    let (mut file, _) = nex_writer::read_docx(&package, &mut media).unwrap();
    file.doc.content.truncate(1);
    let (saved, _) = nex_writer::write_docx(&file, Some(&package), &media).unwrap();
    check(saved, FileFormat::Docm, main, "word", enabled);
}

#[test]
fn workbooks_keep_macros() {
    let (main, plain, enabled) = (
        "xl/workbook.xml",
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml",
        "application/vnd.ms-excel.sheet.macroEnabled.main+xml",
    );
    let bytes = include_bytes!("../../../tests/fixtures/wps-sales.xlsx");
    let package = with_macros(bytes, main, "xl", plain, enabled);
    let mut media = MediaStore::default();
    let mut book = nex_sheets::xlsx::read(&package, &mut media).unwrap().book;
    let edit = serde_json::json!({"do": "input", "sheet": 0, "cells": [{"row": 1, "col": 1, "text": "42"}]});
    book.apply(serde_json::from_value(edit).unwrap()).unwrap();
    let (saved, _) = nex_sheets::xlsx::write(&book, Some(&package), &media).unwrap();
    check(saved, FileFormat::Xlsm, main, "xl", enabled);
}

#[test]
fn presentations_keep_macros() {
    let (main, plain, enabled) = (
        "ppt/presentation.xml",
        "application/vnd.openxmlformats-officedocument.presentationml.presentation.main+xml",
        "application/vnd.ms-powerpoint.presentation.macroEnabled.main+xml",
    );
    let bytes = include_bytes!("../../../tests/fixtures/wps-launch.pptx");
    let package = with_macros(bytes, main, "ppt", plain, enabled);
    let mut media = MediaStore::default();
    let (mut deck, _) = nex_slides::read_pptx(&package, &mut media).unwrap();
    deck.slides.truncate(1);
    let (saved, _) = nex_slides::write_pptx(&deck, Some(&package), &media).unwrap();
    check(saved, FileFormat::Pptm, main, "ppt", enabled);
}
