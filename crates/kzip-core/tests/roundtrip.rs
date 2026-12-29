//! Ce que K. Zip écrit, K. Zip le relit à l'identique.

mod common;

use common::*;
use kzip_core::create::{WriteOptions, ZipMethod, format_from_name};
use kzip_core::edit::{self, EditPlan};
use kzip_core::extract::{ExtractOptions, Layout, Overwrite, extract};
use kzip_core::inputs::{self, CreateOptions};
use kzip_core::{Archive, CancelToken, Control, Error, Limits, Source, split};
use std::fs;

fn options(name: &str) -> CreateOptions {
    let write = WriteOptions { format: format_from_name(name).unwrap(), level: 3, ..WriteOptions::default() };
    CreateOptions { write, verify: true, ..CreateOptions::default() }
}

fn check(name: &str, options: &CreateOptions) {
    let dir = tempfile::tempdir().unwrap();
    let input = sample(dir.path());
    let archive = dir.path().join(name);
    let report = pack(&input, &archive, options);
    assert_eq!(report.files, 4, "{name}");
    assert!(report.verified);

    let out = dir.path().join("sortie");
    let extraction = ExtractOptions {
        password: options.write.password.clone(),
        ..ExtractOptions::to(&out)
    };
    let done = extract(&open(&report.outputs[0]), &extraction, Control::default()).unwrap();
    assert!(done.is_clean(), "{name} : {done:?}");
    assert_eq!(done.files, 4, "{name}");
    assert_eq!(snapshot(&out.join("Dossier été")), snapshot(&input), "{name}");
    let date = |p: &std::path::Path| {
        let t = fs::metadata(p.join("lisez-moi.txt")).unwrap().modified().unwrap();
        t.duration_since(std::time::UNIX_EPOCH).unwrap().as_secs()
    };
    assert!(date(&input).abs_diff(date(&out.join("Dossier été"))) <= 1, "{name} : date");
}

#[test]
fn conteneurs() {
    for name in ["a.zip", "a.7z", "a.tar", "a.tar.gz", "a.tar.bz2", "a.tar.xz", "a.tar.zst", "a.tar.lz4", "a.tar.br"] {
        check(name, &options(name));
    }
}

#[test]
fn methodes_zip() {
    for zip_method in [ZipMethod::Deflate, ZipMethod::Zstd, ZipMethod::Bzip2, ZipMethod::Xz] {
        let mut o = options("a.zip");
        o.write.zip_method = zip_method;
        check("a.zip", &o);
    }
}

#[test]
fn niveaux_extremes() {
    for level in [0, 1, 9] {
        for name in ["a.zip", "a.7z", "a.tar.zst"] {
            let mut o = options(name);
            o.write.level = level;
            check(name, &o);
        }
    }
}

#[test]
fn mots_de_passe() {
    for (name, hide) in [("a.zip", false), ("a.7z", false), ("a.7z", true)] {
        let mut o = options(name);
        o.write.password = Some("clé très longue 日本".into());
        o.write.encrypt_names = hide;
        check(name, &o);

        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join(name);
        pack(&sample(dir.path()), &archive, &o);
        let archive = open(&archive);
        let bad = archive.test(Some("faux"), &guard(Limits::default(), &archive));
        assert!(matches!(bad, Err(Error::BadPassword)), "{name} {hide} : {bad:?}");
        let none = archive.test(None, &guard(Limits::default(), &archive));
        assert!(matches!(none, Err(Error::PasswordRequired)), "{name} {hide} : {none:?}");
        let listing = archive.list(None, &guard(Limits::default(), &archive));
        assert_eq!(listing.is_err(), hide, "{name}");
    }
}

#[test]
fn chiffrement_refuse_quand_le_format_ne_sait_pas() {
    let mut o = options("a.tar.gz");
    o.write.password = Some("x".into());
    assert!(matches!(o.write.validate(), Err(Error::UnsupportedFeature(_))));
}

#[test]
fn fichiers_seuls() {
    for name in ["n.txt.gz", "n.txt.bz2", "n.txt.xz", "n.txt.zst", "n.txt.lz4", "n.txt.br"] {
        let dir = tempfile::tempdir().unwrap();
        let input = dir.path().join("n.txt");
        fs::write(&input, "contenu\n".repeat(5000)).unwrap();
        let path = dir.path().join(name);
        pack(&input, &path, &options(name));
        let archive = open(&path);
        let entries = archive.list(None, &guard(Limits::default(), &archive)).unwrap();
        assert_eq!(entries[0].path, "n.txt", "{name}");
        let data = archive.read_entry(0, None, &guard(Limits::default(), &archive), 1 << 20).unwrap();
        assert_eq!(data, fs::read(&input).unwrap(), "{name}");
    }
}

#[test]
fn volumes() {
    let dir = tempfile::tempdir().unwrap();
    let input = sample(dir.path());
    let archive = dir.path().join("a.7z");
    let o = CreateOptions { volume_bytes: Some(100_000), ..options("a.7z") };
    let report = pack(&input, &archive, &o);
    assert!(report.outputs.len() >= 3);
    assert!(!archive.exists());
    let first = open(&report.outputs[0]);
    assert_eq!(first.test(None, &guard(Limits::default(), &first)).unwrap().files, 4);

    let joined = dir.path().join("entier.7z");
    split::join(&report.outputs[0], &joined, &Control::default()).unwrap();
    let whole = open(&joined);
    assert!(whole.test(None, &guard(Limits::default(), &whole)).unwrap().failures.is_empty());
}

#[test]
fn conversion_sans_perte() {
    let dir = tempfile::tempdir().unwrap();
    let input = sample(dir.path());
    let zip = dir.path().join("a.zip");
    pack(&input, &zip, &options("a.zip"));
    for name in ["b.7z", "b.tar.zst", "b.tar"] {
        let target = dir.path().join(name);
        let o = options(name).write;
        edit::convert(&open(&zip), None, &target, &o, &Limits::default(), &Control::default()).unwrap();
        let out = dir.path().join(format!("sortie-{name}"));
        extract(&open(&target), &ExtractOptions::to(&out), Control::default()).unwrap();
        assert_eq!(snapshot(&out.join("Dossier été")), snapshot(&input), "{name}");
    }
}

#[test]
fn modification() {
    for name in ["a.zip", "a.7z", "a.tar.gz"] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(name);
        pack(&sample(dir.path()), &path, &options(name));
        let extra = dir.path().join("ajout.txt");
        fs::write(&extra, "ajout").unwrap();
        let plan = EditPlan {
            remove: vec!["Dossier été/sous".into()],
            rename: vec![("Dossier été/vide.bin".into(), "Dossier été/rien.bin".into())],
            add: vec![extra],
            add_into: "nouveau".into(),
            ..EditPlan::default()
        };
        let o = options(name).write;
        let report = edit::edit(&path, &o, &plan, &Limits::default(), &Control::default()).unwrap();
        assert_eq!(report.added, 1);
        let archive = open(&path);
        let mut names: Vec<_> = archive
            .list(None, &guard(Limits::default(), &archive))
            .unwrap()
            .into_iter()
            .filter(|e| e.is_file())
            .map(|e| e.path)
            .collect();
        names.sort();
        assert_eq!(names, ["Dossier été/lisez-moi.txt", "Dossier été/rien.bin", "nouveau/ajout.txt"], "{name}");
    }
}

#[test]
fn exclusions() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.zip");
    let o = CreateOptions { exclude: vec!["*.bin".into(), "vide".into()], ..options("a.zip") };
    assert_eq!(pack(&sample(dir.path()), &path, &o).files, 2);
}

#[test]
fn politiques_d_ecrasement() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.zip");
    fs::write(&path, raw_zip(&[file("a.txt", b"neuf")])).unwrap();
    let out = dir.path().join("out");
    let run = |overwrite| {
        fs::create_dir_all(&out).unwrap();
        fs::write(out.join("a.txt"), "ancien").unwrap();
        let o = ExtractOptions { overwrite, layout: Layout::Flat, ..ExtractOptions::to(&out) };
        extract(&open(&path), &o, Control::default())
    };
    let old = || fs::read_to_string(out.join("a.txt")).unwrap();
    assert_eq!(run(Overwrite::Skip).unwrap().skipped.len(), 1);
    assert_eq!(old(), "ancien");
    assert!(matches!(run(Overwrite::Fail), Err(Error::AlreadyExists(_))));
    assert_eq!(old(), "ancien");
    assert_eq!(run(Overwrite::Rename).unwrap().renamed[0].to, "a (2).txt");
    assert_eq!(old(), "ancien");
    run(Overwrite::Replace).unwrap();
    assert_eq!(old(), "neuf");
}

#[test]
fn annulation() {
    let dir = tempfile::tempdir().unwrap();
    let input = sample(dir.path());
    let token = CancelToken::default();
    token.cancel();
    let control = Control::new(token);
    let path = dir.path().join("a.zip");
    let result = inputs::create(&[input], &path, &options("a.zip"), &control);
    assert!(matches!(result, Err(Error::Cancelled)));
    let left = fs::read_dir(dir.path()).unwrap().count();
    assert_eq!(left, 1, "aucun fichier temporaire ne doit rester");
}

#[test]
fn une_archive_existante_n_est_pas_ecrasee() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.zip");
    fs::write(&path, "précieux").unwrap();
    let input = sample(dir.path());
    let result = inputs::create(&[input], &path, &options("a.zip"), &Control::default());
    assert!(matches!(result, Err(Error::AlreadyExists(_))));
    assert_eq!(fs::read_to_string(&path).unwrap(), "précieux");
}

#[test]
fn format_reconnu_au_contenu() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.7z");
    pack(&sample(dir.path()), &path, &options("a.7z"));
    let archive = Archive::open(Source::from_bytes("facture.pdf", fs::read(&path).unwrap())).unwrap();
    assert_eq!(archive.format(), format_from_name("x.7z").unwrap());
}

#[test]
fn les_noms_caches_le_restent() {
    let dir = tempfile::tempdir().unwrap();
    let mut o = options("a.7z");
    o.write.password = Some("secret".into());
    o.write.encrypt_names = true;
    let path = dir.path().join("a.7z");
    pack(&sample(dir.path()), &path, &o);
    o.write.encrypt_names = false;
    let plan = EditPlan { remove: vec!["Dossier été/lisez-moi.txt".into()], ..EditPlan::default() };
    edit::edit(&path, &o.write, &plan, &Limits::default(), &Control::default()).unwrap();
    let archive = open(&path);
    let list = archive.list(None, &guard(Limits::default(), &archive));
    assert!(matches!(list, Err(Error::PasswordRequired)), "les noms sont lisibles");
}
