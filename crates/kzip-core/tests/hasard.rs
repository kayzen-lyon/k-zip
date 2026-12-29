//! Archives abîmées au hasard : jamais de panique, jamais d'écriture au-dehors.

mod common;

use common::*;
use kzip_core::create::{WriteOptions, format_from_name};
use kzip_core::extract::{ExtractOptions, extract};
use kzip_core::inputs::CreateOptions;
use kzip_core::{Archive, Control, Guard, Limits, Source, paths};
use proptest::prelude::*;
use std::fs;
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
        .collect()
});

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
    #![proptest_config(ProptestConfig { cases: 400, failure_persistence: None, ..ProptestConfig::default() })]

    #[test]
    fn mutations(
        which in 0..NAMES.len(),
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
