//! Damages real documents in many ways, then reads and saves them. Errors are fine; crashes,
//! hangs and packages with broken structure are not. `NEX_DAMAGE_ROUNDS` runs more rounds.
#![allow(clippy::unwrap_used, reason = "test code")]

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::{Duration, Instant};

use nex_core::{MediaStore, Package};

/// A small generator, so that every failure can be repeated from its seed.
struct Random(u64);
impl Random {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, limit: usize) -> usize {
        (self.next() % limit.max(1) as u64) as usize
    }
    fn pick<'a, T: ?Sized>(&mut self, list: &[&'a T]) -> &'a T {
        list[self.below(list.len())]
    }
}

const VALUES: [&str; 22] = [
    "",
    "0",
    "-1",
    "1",
    "255",
    "65536",
    "2147483648",
    "-2147483649",
    "4294967296",
    "99999999999999999999999",
    "1e308",
    "-1e308",
    "NaN",
    "inf",
    "0.0000001",
    "true",
    "\u{fffd}é🙂",
    "A1:XFD1048576",
    "XFE1048577",
    "$A$0",
    "../../../../x",
    "rId999",
];

/// The byte ranges of all tags, or of all attribute values.
fn ranges(xml: &str, attributes: bool) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(start) = xml[at..].find('<').map(|p| p + at) {
        let Some(end) = xml[start..].find('>').map(|p| p + start + 1) else {
            break;
        };
        if attributes {
            let mut inner = start;
            while let Some(from) = xml[inner..end].find("=\"").map(|p| p + inner + 2) {
                let Some(to) = xml[from..end].find('"').map(|p| p + from) else {
                    break;
                };
                found.push((from, to));
                inner = to + 1;
            }
        } else {
            found.push((start, end));
        }
        at = end;
    }
    found
}

fn damage(xml: &str, random: &mut Random) -> Vec<u8> {
    let way = random.below(12);
    let attributes = way < 6;
    let places = ranges(xml, attributes);
    if places.is_empty() {
        return Vec::new();
    }
    let (from, to) = places[random.below(places.len())];
    let (before, middle, after) = (&xml[..from], &xml[from..to], &xml[to..]);
    match way {
        0..=5 => [before, random.pick(&VALUES), after].concat().into_bytes(),
        // An element without children disappears; any other tag leaves unbalanced XML.
        6 | 7 => {
            let single: Vec<_> = places
                .iter()
                .filter(|(a, b)| xml[*a..*b].ends_with("/>"))
                .collect();
            match single.get(random.below(single.len())) {
                Some((a, b)) => [&xml[..*a], &xml[*b..]].concat().into_bytes(),
                None => [before, after].concat().into_bytes(),
            }
        }
        8 => [before, middle, middle, after].concat().into_bytes(),
        9 => {
            // Moves a tag to another place.
            let (other, _) = places[random.below(places.len())];
            [&xml[..other], middle, &xml[other..]].concat().into_bytes()
        }
        10 => {
            // Replaces the text that follows a tag.
            let rest = after.find('<').map_or("", |p| &after[p..]);
            [before, middle, random.pick(&VALUES), rest]
                .concat()
                .into_bytes()
        }
        _ => {
            let mut bytes = xml.as_bytes().to_vec();
            for _ in 0..=random.below(4) {
                let at = random.below(bytes.len());
                bytes[at] = random.next() as u8;
            }
            bytes
        }
    }
}

const THREADS: usize = 4;

fn check(name: &str, original: &[u8], work: impl Fn(Package) -> Option<Vec<u8>> + Sync) {
    let rounds: u64 = std::env::var("NEX_DAMAGE_ROUNDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(400);
    let package = Package::open(original.to_vec()).unwrap();
    let mut names: Vec<String> = package.names().map(str::to_owned).collect();
    // A fixed order, so that a seed always does the same damage.
    names.sort();
    let parts: Vec<(String, Vec<u8>)> = names
        .into_iter()
        .map(|n| (n.clone(), package.read(&n).unwrap()))
        .collect();
    let texts: Vec<usize> = (0..parts.len())
        .filter(|i| parts[*i].0.ends_with(".xml") || parts[*i].0.ends_with(".rels"))
        .collect();
    let run = |first: u64| {
        let mut failures = Vec::new();
        let mut opened = 0;
        for seed in (first..=rounds).step_by(THREADS) {
            let mut random = Random(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15));
            let mut changed = parts.clone();
            let mut touched = Vec::new();
            for _ in 0..=random.below(3) {
                let at = texts[random.below(texts.len())];
                touched.push(changed[at].0.clone());
                changed[at].1 = match random.below(25) {
                    0 => Vec::new(),
                    _ => match std::str::from_utf8(&changed[at].1) {
                        Ok(xml) => damage(xml, &mut random),
                        Err(_) => continue,
                    },
                };
            }
            if random.below(20) == 0 {
                changed.remove(random.below(parts.len()));
            }
            let list: Vec<(&str, &[u8])> = changed
                .iter()
                .map(|(n, b)| (n.as_str(), b.as_slice()))
                .collect();
            let started = Instant::now();
            let result = catch_unwind(AssertUnwindSafe(|| {
                let bytes = Package::build(&list).unwrap();
                Package::open(bytes).ok().and_then(|p| {
                    let broken = !p.problems().is_empty();
                    work(p).map(|saved| (broken, saved))
                })
            }));
            let time = started.elapsed();
            match result {
                Err(_) => failures.push(format!("seed {seed} crashed ({touched:?})")),
                Ok(Some((broken, saved))) => {
                    opened += 1;
                    let problems = Package::open(saved).map(|p| p.problems());
                    match problems {
                        Err(error) => {
                            failures.push(format!("seed {seed} saved an unreadable file: {error}"))
                        }
                        Ok(list) if !broken && !list.is_empty() => {
                            failures.push(format!(
                                "seed {seed} broke the package ({touched:?}): {list:?}"
                            ));
                        }
                        Ok(_) => {}
                    }
                }
                Ok(None) => {}
            }
            if time > Duration::from_secs(8) {
                failures.push(format!("seed {seed} took {time:?} ({touched:?})"));
            }
        }
        (opened, failures)
    };
    // Rounds do not depend on each other, so several run at once.
    let results: Vec<(u64, Vec<String>)> = std::thread::scope(|scope| {
        let run = &run;
        let threads: Vec<_> = (1..=THREADS as u64)
            .map(|first| scope.spawn(move || run(first)))
            .collect();
        threads.into_iter().map(|t| t.join().unwrap()).collect()
    });
    let opened: u64 = results.iter().map(|r| r.0).sum();
    let failures: Vec<String> = results.into_iter().flat_map(|r| r.1).collect();
    println!("{name}: {opened} of {rounds} damaged files could still be opened and saved");
    assert!(
        opened > rounds / 10,
        "{name}: the damage is too heavy to test anything"
    );
    assert!(
        failures.is_empty(),
        "{name}: {} failures\n{}",
        failures.len(),
        failures[..failures.len().min(25)].join("\n")
    );
}

const REPORT: &[u8] = include_bytes!("../../../tests/fixtures/wps-report.docx");
const SALES: &[u8] = include_bytes!("../../../tests/fixtures/wps-sales.xlsx");
const LAUNCH: &[u8] = include_bytes!("../../../tests/fixtures/wps-launch.pptx");

#[test]
fn documents() {
    check("docx", REPORT, |package| {
        let mut media = MediaStore::default();
        let (file, _) = nex_writer::read_docx(&package, &mut media).ok()?;
        // Through JSON and back, as the interface does it.
        let file = serde_json::from_value(serde_json::to_value(file).unwrap()).unwrap();
        nex_writer::write_docx(&file, Some(&package), &media)
            .ok()
            .map(|(bytes, _)| bytes)
    });
}

#[test]
fn workbooks() {
    check("xlsx", SALES, |package| {
        let mut media = MediaStore::default();
        let mut book = nex_sheets::xlsx::read(&package, &mut media).ok()?.book;
        // An edit makes the sheet be written anew and formulas be calculated.
        for edit in [
            serde_json::json!({"do": "input", "sheet": 0, "cells": [{"row": 1, "col": 1, "text": "42"}]}),
            serde_json::json!({"do": "insert", "sheet": 0, "rows": true, "at": 1, "count": 1}),
        ] {
            if let Ok(edit) = serde_json::from_value(edit) {
                let _ = book.apply(edit);
            }
        }
        let _ = nex_sheets::csv::write(&book, 0);
        nex_sheets::xlsx::write(&book, Some(&package), &media)
            .ok()
            .map(|(bytes, _)| bytes)
    });
}

#[test]
fn open_document_sheets() {
    let package = Package::open(SALES).unwrap();
    let book = nex_sheets::xlsx::read(&package, &mut MediaStore::default())
        .unwrap()
        .book;
    let (ods, _) = nex_sheets::ods::write(&book).unwrap();
    check("ods", &ods, |package| {
        let book = nex_sheets::ods::read(&package).ok()?.book;
        let _ = nex_sheets::ods::write(&book);
        nex_sheets::xlsx::write(&book, None, &MediaStore::default())
            .ok()
            .map(|(bytes, _)| bytes)
    });
}

#[test]
fn presentations() {
    check("pptx", LAUNCH, |package| {
        let mut media = MediaStore::default();
        let (deck, _) = nex_slides::read_pptx(&package, &mut media).ok()?;
        let deck = serde_json::from_value(serde_json::to_value(deck).unwrap()).unwrap();
        nex_slides::write_pptx(&deck, Some(&package), &media)
            .ok()
            .map(|(bytes, _)| bytes)
    });
}

/// Damage to the ZIP itself: cut off, or with single bytes changed.
#[test]
fn containers() {
    let mut random = Random(77);
    for original in [REPORT, SALES, LAUNCH] {
        for _ in 0..300 {
            let mut bytes = original.to_vec();
            if random.below(3) == 0 {
                bytes.truncate(random.below(original.len()));
            } else {
                for _ in 0..=random.below(8) {
                    // The directory at the end is where most mistakes can be made.
                    let near = random.below(2) == 0;
                    let at = if near {
                        bytes.len() - 1 - random.below(900)
                    } else {
                        random.below(bytes.len())
                    };
                    bytes[at] = random.next() as u8;
                }
            }
            if let Ok(package) = Package::open(bytes) {
                let names: Vec<String> = package.names().map(str::to_owned).collect();
                for name in names {
                    let _ = package.read(&name);
                }
                let _ = package.problems();
            }
        }
    }
}

#[test]
fn plain_text_and_csv() {
    let mut random = Random(5);
    for _ in 0..300 {
        let bytes: Vec<u8> = (0..random.below(3000))
            .map(|_| random.next() as u8)
            .collect();
        let _ = nex_writer::read_text(&bytes);
        let _ = nex_sheets::csv::read(&bytes);
    }
}
