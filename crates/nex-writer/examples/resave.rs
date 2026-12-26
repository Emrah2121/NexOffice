//! Opens a DOCX and saves it again without edits: `resave in.docx out.docx`.
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let (Some(input), Some(output)) = (args.next(), args.next()) else {
        return Err("usage: resave <in> <out>".into());
    };
    let package = nex_core::Package::open(std::fs::read(input)?)?;
    let mut media = nex_core::MediaStore::default();
    let (file, warnings) = nex_writer::read_docx(&package, &mut media)?;
    println!("{warnings:?}");
    let (bytes, _) = nex_writer::write_docx(&file, Some(&package), &media)?;
    std::fs::write(output, bytes)?;
    Ok(())
}
