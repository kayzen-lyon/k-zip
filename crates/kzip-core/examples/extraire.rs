use kzip_core::extract::{ExtractOptions, extract};
use kzip_core::{Archive, Control, Guard, Limits, Result, Source};
use std::path::Path;

fn main() -> Result<()> {
    let archive = Archive::open(Source::from_path(Path::new("recu.zip"))?)?;
    let guard = Guard::new(Limits::strict(), Control::default(), archive.source().len());
    for entry in archive.list(None, &guard)? {
        println!("{} ({} octets)", entry.path, entry.size.unwrap_or(0));
    }

    let options = ExtractOptions { limits: Limits::strict(), ..ExtractOptions::to("sortie") };
    let report = extract(&archive, &options, Control::default())?;
    println!("{} fichiers extraits, {} écartés", report.files, report.skipped.len());
    Ok(())
}
