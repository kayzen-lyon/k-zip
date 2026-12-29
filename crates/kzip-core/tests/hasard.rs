//! Archives abîmées au hasard : jamais de panique, jamais d'écriture au-dehors.

mod common;

use common::*;
use kzip_core::create::{WriteOptions, format_from_name};
use kzip_core::extract::{ExtractOptions, extract};
use kzip_core::inputs::CreateOptions;
use kzip_core::{Archive, Control, Guard, Limits, Source, paths};
use proptest::prelude::*;
use std::fs;
use std::io::{Cursor, Write};
use std::sync::LazyLock;

const NAMES: [&str; 8] = ["a.zip", "a.7z", "a.tar", "a.tar.gz", "a.tar.bz2", "a.tar.xz", "a.tar.zst", "a.tar.lz4"];

static SEEDS: LazyLock<Vec<(String, Vec<u8>)>> = LazyLock::new(|| {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("in");
    fs::create_dir_all(input.join("d")).unwrap();
    fs::write(input.join("a.txt"), "bonjour ".repeat(200)).unwrap();
    fs::write(input.join("d/b.bin"), noise(900, 5)).unwrap();
    NAMES
        .iter()
        .map(|name| {
            let path = dir.path().join(name);
            let write = WriteOptions { format: format_from_name(name).unwrap(), threads: 1, ..WriteOptions::default() };
            pack(&input, &path, &CreateOptions { write, ..CreateOptions::default() });
            ((*name).to_owned(), fs::read(&path).unwrap())
        })
        .chain([("a.ar".to_owned(), ar_seed()), ("a.cpio".to_owned(), cpio_seed()), ("a.cab".to_owned(), cab_seed()), ("a.lzh".to_owned(), lha_seed())])
        .collect()
});

fn ar_seed() -> Vec<u8> {
    let mut out = ar::GnuBuilder::new(Vec::new(), vec![b"un-nom-de-fichier-plutot-long.txt".to_vec(), b"b".to_vec()]);
    for name in ["un-nom-de-fichier-plutot-long.txt", "b"] {
        out.append(&ar::Header::new(name.into(), 7), &b"bonjour"[..]).unwrap();
    }
    out.into_inner().unwrap()
}

fn cpio_seed() -> Vec<u8> {
    let mut writer = cpio::newc::Builder::new("a.txt").mode(0o100_644).write(Vec::new(), 7);
    writer.write_all(b"bonjour").unwrap();
    cpio::newc::trailer(writer.finish().unwrap()).unwrap()
}

fn cab_seed() -> Vec<u8> {
    let mut builder = cab::CabinetBuilder::new();
    let folder = builder.add_folder(cab::CompressionType::MsZip);
    folder.add_file("a.txt");
    folder.add_file("b.txt");
    let mut writer = builder.build(Cursor::new(Vec::new())).unwrap();
    while let Some(mut file) = writer.next_file().unwrap() {
        file.write_all(&noise(500, 9)).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

/// LHA de niveau 0, sans compression.
fn lha_seed() -> Vec<u8> {
    let mut h = vec![0, 0];
    h.extend(b"-lh0-");
    h.extend([7, 0, 0, 0, 7, 0, 0, 0, 0, 0, 0x21, 0x5A, 0x20, 0, 5]);
    h.extend(b"a.txt");
    h.extend([0, 0]);
    h[0] = (h.len() - 2) as u8;
    h[1] = h[2..].iter().fold(0, |s: u8, b| s.wrapping_add(*b));
    h.extend(b"bonjour\0");
    h
}

fn small() -> Limits {
    Limits {
        max_total_bytes: 4 << 20,
        max_entry_bytes: 4 << 20,
        max_entries: 1000,
        max_memory_bytes: 64 << 20,
        max_seconds: 10,
        ..Limits::default()
    }
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 600, failure_persistence: None, ..ProptestConfig::default() })]

    #[test]
    fn mutations(
        which in 0..SEEDS.len(),
        edits in prop::collection::vec((any::<prop::sample::Index>(), any::<u8>()), 1..12),
        cut in prop::option::weighted(0.3, any::<prop::sample::Index>()),
    ) {
        let (name, mut data) = SEEDS[which].clone();
        for (at, value) in edits {
            let at = at.index(data.len());
            data[at] = value;
        }
        if let Some(cut) = cut {
            data.truncate(cut.index(data.len()));
        }
        let parent = tempfile::tempdir().unwrap();
        let target = parent.path().join("cible");
        if let Ok(archive) = Archive::open(Source::from_bytes(name, data)) {
            let _ = kzip_core::inspect::inspect(&archive, None, &Guard::new(small(), Control::default(), 1 << 20));
            let options = ExtractOptions { limits: small(), ..ExtractOptions::to(&target) };
            let _ = extract(&archive, &options, Control::default());
        }
        prop_assert!(fs::read_dir(parent.path()).unwrap().all(|e| e.unwrap().file_name() == "cible"));
    }

    #[test]
    fn un_chemin_nettoye_ne_sort_jamais(raw in "[a-zA-Z.:/\\\\ \u{202E}\0]{0,40}") {
        for windows in [true, false] {
            let clean = paths::clean(&raw, windows);
            if clean.blocked().is_none() {
                let safe = clean.components.iter().all(|c| {
                    !c.is_empty() && c != "." && c != ".." && !c.contains(['/', '\\', '\0'])
                });
                prop_assert!(safe);
                if windows {
                    prop_assert!(clean.components.iter().all(|c| !c.contains(':')));
                }
            }
        }
    }
}
