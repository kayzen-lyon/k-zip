//! RAR en lecture. Les échantillons sont fabriqués par `rars`, en test uniquement :
//! K. Zip ne crée pas de RAR.

mod common;

use common::*;
use kzip_core::extract::{ExtractOptions, extract};
use kzip_core::{Control, Error, Limits};
use rars::{ArchiveVersion, Builder, WriterResources};
use std::fs;
use std::path::PathBuf;

const PASSWORD: &str = "secret";

fn builder(version: ArchiveVersion) -> Builder {
    let mut b = Builder::new(version);
    b.add_directory(b"d".to_vec(), None, None).unwrap();
    b.add_bytes(b"d/a.txt".to_vec(), "bonjour ".repeat(500).into_bytes(), None, None).unwrap();
    b.add_bytes(b"d/vide".to_vec(), Vec::new(), None, None).unwrap();
    b.add_bytes(b"d/b.bin".to_vec(), noise(120_000, 9), None, None).unwrap();
    b
}

fn write(b: &Builder) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.rar");
    b.write_to_path(&path, None).unwrap();
    (dir, path)
}

fn check(path: &std::path::Path, password: Option<&str>) {
    let out = tempfile::tempdir().unwrap();
    let options = ExtractOptions { password: password.map(Into::into), ..ExtractOptions::to(out.path()) };
    let report = extract(&open(path), &options, Control::default()).unwrap();
    assert!(report.is_clean(), "{report:?}");
    assert_eq!(report.files, 3);
    assert_eq!(fs::read(out.path().join("d/b.bin")).unwrap(), noise(120_000, 9));
    assert_eq!(fs::read(out.path().join("d/a.txt")).unwrap(), "bonjour ".repeat(500).into_bytes());
}

#[test]
fn versions() {
    for version in [ArchiveVersion::Rar20, ArchiveVersion::Rar29, ArchiveVersion::Rar40, ArchiveVersion::Rar50, ArchiveVersion::Rar70] {
        let (_dir, path) = write(&builder(version));
        check(&path, None);
    }
}

#[test]
fn solide() {
    let (_dir, path) = write(&builder(ArchiveVersion::Rar50).solid(true));
    check(&path, None);
}

#[test]
fn chiffre() {
    for version in [ArchiveVersion::Rar40, ArchiveVersion::Rar50] {
        for headers in [false, true] {
            let b = builder(version).password(Some(PASSWORD.into())).header_encryption(headers);
            let (_dir, path) = write(&b);
            check(&path, Some(PASSWORD));
            let archive = open(&path);
            let none = archive.test(None, &guard(Limits::default(), &archive));
            assert!(matches!(none, Err(Error::PasswordRequired)), "{version:?} {headers} {none:?}");
            let bad = archive.test(Some("non"), &guard(Limits::default(), &archive));
            let refused = match bad {
                Err(Error::BadPassword | Error::Corrupt(_)) => true,
                Ok(r) => !r.failures.is_empty(),
                _ => false,
            };
            assert!(refused, "{version:?} {headers}");
        }
    }
}

#[test]
fn volumes() {
    let dir = tempfile::tempdir().unwrap();
    let b = builder(ArchiveVersion::Rar50).volume_size(Some(50_000));
    let first = dir.path().join("a.part1.rar");
    let parts = b.write_volumes_to_path(&first, false, &WriterResources::default(), None).unwrap();
    assert!(parts.len() >= 3);
    check(&parts[0], None);
    fs::remove_file(&parts[1]).unwrap();
    let archive = open(&parts[0]);
    assert!(matches!(archive.test(None, &guard(Limits::default(), &archive)), Err(Error::Corrupt(_))));
}

#[test]
fn une_seule_entree() {
    let (_dir, path) = write(&builder(ArchiveVersion::Rar50));
    let archive = open(&path);
    let entries = archive.list(None, &guard(Limits::default(), &archive)).unwrap();
    let wanted = entries.iter().find(|e| e.path == "d/b.bin").unwrap();
    let data = archive.read_entry(wanted.index, None, &guard(Limits::default(), &archive), 1 << 20).unwrap();
    assert_eq!(data, noise(120_000, 9));
}

#[test]
fn contenu_abime() {
    let (_dir, path) = write(&builder(ArchiveVersion::Rar50).store(true));
    let mut data = fs::read(&path).unwrap();
    let at = data.windows(16).position(|w| w == &noise(16, 9)[..]).unwrap();
    data[at + 100] ^= 1;
    let archive = open_bytes("a.rar", data);
    let report = archive.test(None, &guard(Limits::default(), &archive)).unwrap();
    assert_eq!(report.failures.len(), 1, "{report:?}");
}

#[test]
fn lien_hostile() {
    let mut b = Builder::new(ArchiveVersion::Rar50);
    b.add_unix_symlink(b"lien".to_vec(), b"../../etc".to_vec(), true, None, None).unwrap();
    b.add_bytes(b"ok.txt".to_vec(), b"ok".to_vec(), None, None).unwrap();
    let (_dir, path) = write(&b);
    let out = tempfile::tempdir().unwrap();
    let report = extract(&open(&path), &ExtractOptions::to(out.path()), Control::default()).unwrap();
    assert_eq!((report.files, report.skipped.len()), (1, 1));
}
