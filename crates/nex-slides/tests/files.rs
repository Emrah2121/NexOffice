#![allow(clippy::unwrap_used, reason = "test code")]

use nex_core::{MediaStore, Package};
use nex_slides::model::{Fill, Kind, Object, Paragraph, Run, RunProps, Slide, TextBody};
use nex_slides::{Deck, blank, blank_package, read_pptx, write_pptx};

const FIXTURE: &[u8] = include_bytes!("../../../tests/fixtures/wps-launch.pptx");

fn open(bytes: &[u8]) -> (Package, MediaStore, Deck) {
    let package = Package::open(bytes.to_vec()).unwrap();
    let mut media = MediaStore::default();
    let (deck, warnings) = read_pptx(&package, &mut media).unwrap();
    assert_eq!(warnings, Vec::<String>::new());
    (package, media, deck)
}

/// What travels to the interface and back must not change anything.
fn through_json(deck: &Deck) -> Deck {
    serde_json::from_str(&serde_json::to_string(deck).unwrap()).unwrap()
}

fn save(deck: &Deck, package: &Package, media: &MediaStore) -> (Vec<u8>, Vec<String>) {
    let (bytes, warnings) = write_pptx(&through_json(deck), Some(package), media).unwrap();
    let problems = Package::open(bytes.clone()).unwrap().problems();
    assert!(problems.is_empty(), "{problems:#?}");
    (bytes, warnings)
}

fn words(object: &Object) -> String {
    let text = object.text.as_ref().unwrap();
    let lines: Vec<String> = text
        .paragraphs
        .iter()
        .map(|p| p.runs.iter().map(|r| r.text.as_str()).collect())
        .collect();
    lines.join("|")
}

#[test]
fn reads_what_wps_wrote() {
    let (_, _, deck) = open(FIXTURE);
    assert_eq!((deck.width, deck.height), (960.0, 540.0));
    assert_eq!(deck.slides.len(), 3);
    let title = &deck.slides[0].objects[0];
    assert_eq!(words(title), "Launch plan");
    // Position comes from the layout.
    assert!(title.w > 300.0 && title.h > 30.0);
    let size = deck.styles[title.style].0[0].run.size.unwrap();
    assert!(size > 30.0, "{size}");
    assert_eq!(words(&deck.slides[1].objects[1]), "First goal|Second goal");

    let third = &deck.slides[2];
    assert_eq!(
        third.background,
        Some(Fill::Solid {
            color: "#fff0e0".into()
        })
    );
    let [rect, oval, picture, table] = &third.objects[..] else {
        panic!("{} objects", third.objects.len());
    };
    assert_eq!(rect.shape, "rect");
    assert_eq!((rect.x, rect.y, rect.w, rect.h), (60.0, 60.0, 200.0, 100.0));
    assert_eq!(
        oval.fill,
        Some(Fill::Solid {
            color: "accent1".into()
        })
    );
    assert_eq!(oval.line.as_ref().unwrap().color, "accent1;lumMod=75000");
    // Text in a styled shape has the colour of the style.
    let level = &deck.styles[rect.style].0[0];
    assert_eq!(level.run.color.as_deref(), Some("lt1"));
    assert_eq!(picture.kind, Kind::Image);
    assert!(picture.media.is_some());
    assert_eq!(table.label.as_deref(), Some("Table"));
    assert_eq!(table.children.len(), 4);
    assert!(table.children[0].fill.is_some());
}

#[test]
fn an_unchanged_presentation_keeps_every_part() {
    let (package, media, deck) = open(FIXTURE);
    let saved = Package::open(save(&deck, &package, &media).0).unwrap();
    for name in package.names() {
        assert_eq!(
            package.read(name).unwrap(),
            saved.read(name).unwrap(),
            "{name}"
        );
    }
}

#[test]
fn edits_change_only_what_was_edited() {
    let (package, media, mut deck) = open(FIXTURE);
    let slide = &mut deck.slides[2];
    slide.objects[0].x = 100.0;
    let text = slide.objects[0].text.as_mut().unwrap();
    text.paragraphs[0].runs[0].text = "New & <bold>".into();
    text.paragraphs[0].runs[0].props.bold = Some(true);
    slide.objects[3].y += 10.0;
    let (bytes, _) = save(&deck, &package, &media);
    let (saved, _, again) = open(&bytes);
    assert_eq!(
        package.read("ppt/slides/slide1.xml").unwrap(),
        saved.read("ppt/slides/slide1.xml").unwrap()
    );
    let mut expected = deck.slides[2].clone();
    // Formatting is now part of the file's own record.
    for (o, n) in expected.objects.iter_mut().zip(&again.slides[2].objects) {
        if let (Some(o), Some(n)) = (&mut o.text, &n.text) {
            for (o, n) in o.paragraphs.iter_mut().zip(&n.paragraphs) {
                for (o, n) in o.runs.iter_mut().zip(&n.runs) {
                    o.xml.clone_from(&n.xml);
                }
            }
        }
    }
    assert_eq!(again.slides[2], expected);
    let xml = saved.read_text("ppt/slides/slide3.xml").unwrap();
    // The style of the shape and the table's content are still there.
    assert!(xml.contains("<a:fillRef idx=\"1\">") && xml.contains("{5C22544A"));
    assert!(xml.contains("New &amp; &lt;bold&gt;"));
    // The notes stay with their slide.
    assert!(saved.contains("ppt/notesSlides/notesSlide1.xml"));
}

#[test]
fn slides_are_added_copied_moved_and_removed() {
    let (package, media, mut deck) = open(FIXTURE);
    let mut copy = deck.slides[2].clone();
    copy.key = "copy".into();
    copy.objects[0].x = 5.0;
    // A picture and a table taken to another slide bring what they need.
    let mut picture = copy.objects[2].clone();
    picture.id = 50;
    let mut table = copy.objects[3].clone();
    table.id = 51;
    let mut second = deck.slides.remove(1);
    second.objects.push(picture);
    second.objects.push(table);
    let layout = deck
        .layouts
        .iter()
        .position(|l| !l.placeholders.is_empty())
        .unwrap();
    let mut new = Slide {
        key: "new".into(),
        part: None,
        layout,
        background: Some(Fill::Gradient {
            stops: vec![(0.0, "accent1".into()), (1.0, "#ffffff;alpha=50000".into())],
            angle: 90.0,
            radial: false,
        }),
        hidden: true,
        fixed: true,
        objects: deck.layouts[layout].placeholders.clone(),
    };
    for (i, object) in new.objects.iter_mut().enumerate() {
        object.id = i as u32 + 2;
        object.label = None;
    }
    let text = new.objects[0].text.as_mut().unwrap();
    text.paragraphs = vec![Paragraph {
        runs: vec![Run {
            text: "Hello\nagain".into(),
            link: Some("https://example.com/?a=1&b=2".into()),
            props: RunProps {
                color: Some("accent2".into()),
                ..RunProps::default()
            },
            ..Run::default()
        }],
        ..Paragraph::default()
    }];
    let shape = Object {
        id: 40,
        name: "Star".into(),
        shape: "star5".into(),
        x: 10.0,
        y: 20.0,
        w: 30.0,
        h: 40.0,
        rotation: 45.0,
        fill: Some(Fill::Solid {
            color: "accent3".into(),
        }),
        text: Some(TextBody::default()),
        ..Object::default()
    };
    new.objects.push(shape.clone());
    // The first slide goes, the copy comes first.
    let third = deck.slides.remove(1);
    deck.slides = vec![copy, third, second, new];
    let (bytes, _) = save(&deck, &package, &media);
    let (saved, _, again) = open(&bytes);
    assert_eq!(again.slides.len(), 4);
    assert!(!saved.contains("ppt/slides/slide1.xml"));
    let texts: Vec<usize> = again.slides.iter().map(|s| s.objects.len()).collect();
    assert_eq!(texts[0..3], [4, 4, 4]);
    assert_eq!(again.slides[0].objects[0].x, 5.0);
    assert_eq!(again.slides[1].objects[0].x, 60.0);
    assert_eq!(again.slides[2].objects[2].kind, Kind::Image);
    assert!(again.slides[2].objects[2].media.is_some());
    assert_eq!(again.slides[2].objects[3].children.len(), 4);
    let last = &again.slides[3];
    assert!(last.hidden);
    assert_eq!(last.background, deck.slides[3].background);
    assert_eq!(words(&last.objects[0]), "Hello\nagain");
    let run = &last.objects[0].text.as_ref().unwrap().paragraphs[0].runs[0];
    assert_eq!(run.link.as_deref(), Some("https://example.com/?a=1&b=2"));
    assert_eq!(run.props.color.as_deref(), Some("accent2"));
    let star = last.objects.last().unwrap();
    assert_eq!(
        (&star.shape, star.rotation, &star.fill),
        (&shape.shape, 45.0, &shape.fill)
    );
    // Only one slide has the notes.
    let notes: usize = saved
        .names()
        .filter(|n| n.starts_with("ppt/slides/_rels"))
        .filter(|n| saved.read_text(n).unwrap().contains("notesSlide"))
        .count();
    assert_eq!(notes, 1);
}

#[test]
fn placeholders_inherit_until_they_are_moved() {
    let package = blank_package().unwrap();
    assert!(package.problems().is_empty(), "{:#?}", package.problems());
    let mut deck = blank().unwrap();
    assert!(deck.slides.is_empty() && deck.layouts.len() == 6);
    let mut objects = deck.layouts[1].placeholders.clone();
    for (i, object) in objects.iter_mut().enumerate() {
        object.id = i as u32 + 2;
        object.label = None;
    }
    objects[1].h = 200.0;
    deck.slides.push(Slide {
        key: "a".into(),
        part: None,
        layout: 1,
        background: None,
        hidden: false,
        fixed: true,
        objects,
    });
    let theme = &mut deck.themes[0];
    theme.colors.insert("accent1".into(), "#aa0000".into());
    theme.major = "Georgia".into();
    let (bytes, _) = write_pptx(&through_json(&deck), None, &MediaStore::default()).unwrap();
    let (saved, _, again) = open(&bytes);
    assert!(saved.problems().is_empty(), "{:#?}", saved.problems());
    let xml = saved.read_text("ppt/slides/slide1.xml").unwrap();
    assert_eq!(
        xml.matches("<a:off").count(),
        1,
        "only the moved box has a place: {xml}"
    );
    assert_eq!(again.themes, deck.themes);
    assert_eq!(again.slides[0].objects[1].h, 200.0);
    assert_eq!(
        again.slides[0].objects[0].w,
        deck.layouts[1].placeholders[0].w
    );
}

#[test]
fn a_new_layout_changes_what_is_inherited() {
    let (package, media, mut deck) = open(FIXTURE);
    // The title slide gets the layout of the second slide. The title keeps its own place.
    let target = deck.slides[1].layout;
    let title = deck.slides[1].objects[0].placeholder.clone();
    let before = deck.slides[0].objects[0].clone();
    deck.slides[0].layout = target;
    deck.slides[0].objects[0].placeholder.clone_from(&title);
    deck.slides[0].objects.truncate(1);
    let (bytes, _) = save(&deck, &package, &media);
    let (_, _, again) = open(&bytes);
    let after = &again.slides[0].objects[0];
    assert_eq!(again.slides[0].layout, target);
    assert_eq!(after.placeholder, title);
    assert_eq!(
        (after.x, after.y, after.w, after.h),
        (before.x, before.y, before.w, before.h)
    );
    assert_eq!(
        after.text.as_ref().unwrap().anchor,
        before.text.unwrap().anchor
    );
    assert_eq!(after.style, deck.slides[1].objects[0].style);
}

#[test]
fn damaged_files_are_refused_without_a_crash() {
    let package = Package::open(FIXTURE.to_vec()).unwrap();
    for name in [
        "ppt/presentation.xml",
        "ppt/slides/slide2.xml",
        "ppt/slideMasters/slideMaster1.xml",
    ] {
        for damage in ["", "<x/>", "<p:sld"] {
            let mut changes = nex_core::opc::Changes::new();
            changes.insert(name.into(), Some(damage.as_bytes().to_vec()));
            let broken = Package::open(package.save(changes).unwrap()).unwrap();
            // Either an error or fewer objects, never a panic.
            let _ = read_pptx(&broken, &mut MediaStore::default());
        }
    }
}
