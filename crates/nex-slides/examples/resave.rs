//! Saves presentations for a check in another office program.
//! `cargo run -p nex-slides --example resave -- <in.pptx> <folder>`
#![allow(clippy::unwrap_used, clippy::print_stdout, reason = "test tool")]

use nex_core::{MediaStore, Package};
use nex_slides::model::{Fill, Paragraph, Run, Slide};
use nex_slides::{blank, read_pptx, write_pptx};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (input, folder) = (&args[0], &args[1]);
    let package = Package::open(std::fs::read(input).unwrap()).unwrap();
    let mut media = MediaStore::default();
    let (mut deck, warnings) = read_pptx(&package, &mut media).unwrap();
    println!("{} slides, warnings: {warnings:?}", deck.slides.len());

    // Every slide moved and copied, so that all of them are written.
    let copies: Vec<Slide> = deck
        .slides
        .iter()
        .enumerate()
        .map(|(i, s)| Slide {
            key: format!("copy{i}"),
            ..s.clone()
        })
        .collect();
    for slide in &mut deck.slides {
        for object in &mut slide.objects {
            object.x += 4.0;
            if let Some(run) = object
                .text
                .iter_mut()
                .flat_map(|t| &mut t.paragraphs)
                .flat_map(|p| &mut p.runs)
                .next()
            {
                run.props.italic = Some(true);
            }
        }
    }
    deck.slides.extend(copies);
    let (bytes, warnings) = write_pptx(&deck, Some(&package), &media).unwrap();
    println!("edited: {warnings:?}");
    std::fs::write(format!("{folder}/edited.pptx"), bytes).unwrap();

    let mut deck = blank().unwrap();
    for (layout, sketch) in deck.layouts.iter().enumerate() {
        let mut objects = sketch.placeholders.clone();
        for (i, object) in objects.iter_mut().enumerate() {
            object.id = i as u32 + 2;
            let label = object.label.take().unwrap_or_default();
            object.text.as_mut().unwrap().paragraphs = vec![Paragraph {
                runs: vec![Run {
                    text: label,
                    ..Run::default()
                }],
                ..Paragraph::default()
            }];
        }
        deck.slides.push(Slide {
            key: format!("n{layout}"),
            part: None,
            layout,
            background: (layout == 5).then(|| Fill::Solid {
                color: "accent1;lumMod=50000".into(),
            }),
            hidden: false,
            fixed: true,
            objects,
        });
    }
    let (bytes, _) = write_pptx(&deck, None, &MediaStore::default()).unwrap();
    std::fs::write(format!("{folder}/new.pptx"), bytes).unwrap();
}
