//! Archives hostiles : rien ne doit sortir du dossier, rien ne doit saturer la machine.

mod common;

use common::*;
use kzip_core::extract::{
    ContentInspector, ContentVerdict, ExtractOptions, Layout, Links, SkipReason, extract,
};
use kzip_core::edit::EditPlan;
use kzip_core::inspect::{FindingCode, Severity, inspect};
use kzip_core::{Archive, Control, Entry, Error, LimitKind, Limits, salvage};
use std::fs;
use std::path::Path;

/// Extrait dans `parent/cible` et vérifie que `parent` n'a rien reçu d'autre.
fn contained(name: &str, data: Vec<u8>, links: Links) -> (tempfile::TempDir, kzip_core::extract::ExtractReport) {
    let parent = tempfile::tempdir().unwrap();
    let target = parent.path().join("cible");
    let options = ExtractOptions { links, layout: Layout::Flat, ..ExtractOptions::to(&target) };
    let report = extract(&open_bytes(name, data), &options, Control::default()).unwrap();
    let outside: Vec<_> = fs::read_dir(parent.path())
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .filter(|n| n != "cible")
        .collect();
    assert!(outside.is_empty(), "fichiers hors du dossier : {outside:?}");
    (parent, report)
}

#[test]
fn zip_slip() {
    let names = ["../fuite.txt", "a/../../fuite.txt", "..\\fuite.txt", "a\\..\\..\\fuite.txt", "x/.. /../../fuite.txt"];
    let entries: Vec<_> = names.iter().map(|n| file(n, b"x")).collect();
    let (_dir, report) = contained("a.zip", raw_zip(&entries), Links::Block);
    assert_eq!(report.files, 0);
    assert_eq!(report.skipped.len(), names.len());
    assert!(report.skipped.iter().all(|s| s.reason == SkipReason::UnsafePath));
}

#[test]
fn tar_slip() {
    let data = raw_tar(&[("../fuite.txt", b'0', "", b"x"), ("ok.txt", b'0', "", b"ok")]);
    let (dir, report) = contained("a.tar", data, Links::Block);
    assert_eq!(report.files, 1);
    assert!(dir.path().join("cible/ok.txt").exists());
}

#[test]
fn chemins_absolus_ramenes_dans_le_dossier() {
    let data = raw_zip(&[file("/etc/passwd", b"x"), file("C:\\Windows\\evil.dll", b"y")]);
    let (dir, report) = contained("a.zip", data, Links::Block);
    assert_eq!(report.files, 2);
    assert!(dir.path().join("cible/etc/passwd").exists());
    assert!(dir.path().join("cible/Windows/evil.dll").exists());
}

#[test]
fn ecriture_a_travers_un_lien() {
    // Le classique : un lien vers l'extérieur, puis un fichier « dans » ce lien.
    for links in [Links::Block, Links::KeepInside] {
        let data = raw_tar(&[("lien", b'2', "..", b""), ("lien/fuite.txt", b'0', "", b"x")]);
        let (dir, _) = contained("a.tar", data, links);
        assert!(!dir.path().join("fuite.txt").exists());
    }
}

#[test]
fn liens_physiques() {
    let secret = tempfile::NamedTempFile::new().unwrap();
    let outside = secret.path().to_string_lossy().into_owned();
    let outside = if outside.len() > 99 { "../../secret".to_owned() } else { outside };
    let data = raw_tar(&[
        ("a.txt", b'0', "", b"contenu"),
        ("copie.txt", b'1', "a.txt", b""),
        ("vol.txt", b'1', &outside, b""),
    ]);
    let (dir, report) = contained("a.tar", data, Links::Block);
    assert_eq!(fs::read(dir.path().join("cible/copie.txt")).unwrap(), b"contenu");
    assert!(!dir.path().join("cible/vol.txt").exists());
    assert_eq!(report.skipped[0].reason, SkipReason::LinkEscapes);
}

#[test]
fn liens_symboliques_bloques_et_signales() {
    let data = raw_zip(&[link("passwd", "/etc/passwd"), link("voisin", "ok.txt"), file("ok.txt", b"x")]);
    let archive = open_bytes("a.zip", data.clone());
    let found = inspect(&archive, None, &guard(Limits::default(), &archive)).unwrap().findings;
    assert!(found.iter().any(|f| f.code == FindingCode::LinkEscapes && f.severity == Severity::Danger));
    assert!(found.iter().any(|f| f.code == FindingCode::Link));
    let (_dir, report) = contained("a.zip", data, Links::Block);
    assert_eq!(report.files, 1);
    assert_eq!(report.skipped.len(), 2);
}

#[test]
fn dossier_deja_remplace_par_un_lien() {
    let parent = tempfile::tempdir().unwrap();
    let (target, other) = (parent.path().join("cible"), parent.path().join("ailleurs"));
    fs::create_dir_all(&target).unwrap();
    fs::create_dir_all(&other).unwrap();
    if !directory_link(&other, &target.join("piege")) {
        return;
    }
    let options = ExtractOptions { layout: Layout::Flat, ..ExtractOptions::to(&target) };
    let archive = open_bytes("a.zip", raw_zip(&[file("piege/x.txt", b"x")]));
    let report = extract(&archive, &options, Control::default()).unwrap();
    assert_eq!(report.failures[0].code, "unsafe_path");
    assert_eq!(fs::read_dir(&other).unwrap().count(), 0);
}

#[cfg(windows)]
fn directory_link(target: &Path, link: &Path) -> bool {
    // Une jonction ne demande aucun droit particulier, contrairement à un lien.
    std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(link)
        .arg(target)
        .output()
        .is_ok_and(|o| o.status.success())
}

#[cfg(unix)]
fn directory_link(target: &Path, link: &Path) -> bool {
    std::os::unix::fs::symlink(target, link).is_ok()
}

#[test]
fn noms_qui_se_confondent() {
    let data = raw_zip(&[file("Rapport.txt", b"1"), file("rapport.TXT", b"2")]);
    let (dir, report) = contained("a.zip", data, Links::Block);
    assert_eq!(report.files, 2);
    assert_eq!(snapshot(&dir.path().join("cible")).len(), 2);
    assert_eq!(fs::read(dir.path().join("cible/Rapport.txt")).unwrap(), b"1");

    let tar = raw_tar(&[("a", b'0', "", b"1"), ("a", b'0', "", b"2")]);
    let (dir, _) = contained("a.tar", tar, Links::Block);
    assert_eq!(fs::read(dir.path().join("cible/a")).unwrap(), b"1");
}

#[test]
fn doublon_cache_signale() {
    let archive = open_bytes("a.zip", raw_zip(&[file("a", b"1"), file("a", b"2")]));
    let report = inspect(&archive, None, &guard(Limits::default(), &archive)).unwrap();
    assert!(report.findings.iter().any(|f| f.code == FindingCode::HiddenDuplicates));
}

fn bomb(bytes: u64) -> Vec<u8> {
    use kzip_core::create::{MemoryOutput, Meta, WriteOptions, writer};
    use std::io::Read;
    let out = MemoryOutput::default();
    let mut zip = writer(Box::new(out.clone()), &WriteOptions::default()).unwrap();
    let meta = Meta { path: "zeros.bin".into(), size: Some(bytes), ..Meta::default() };
    zip.file(&meta, &mut std::io::repeat(0).take(bytes)).unwrap();
    zip.finish().unwrap();
    out.into_bytes()
}

fn limited(data: Vec<u8>, limits: Limits) -> (Error, usize) {
    let dir = tempfile::tempdir().unwrap();
    let options = ExtractOptions { limits, ..ExtractOptions::to(dir.path()) };
    let error = extract(&open_bytes("a.zip", data), &options, Control::default()).unwrap_err();
    (error, fs::read_dir(dir.path()).unwrap().count())
}

#[test]
fn bombes() {
    const MIB: u64 = 1024 * 1024;
    let data = bomb(64 * MIB);
    let base = Limits::default();
    let cases = [
        (Limits { ratio_floor_bytes: MIB, ..base.clone() }, LimitKind::Ratio),
        (Limits { max_total_bytes: MIB, ..base.clone() }, LimitKind::TotalSize),
        (Limits { max_entry_bytes: MIB, ..base.clone() }, LimitKind::FileSize),
    ];
    for (limits, expected) in cases {
        let (error, left) = limited(data.clone(), limits);
        assert!(matches!(error, Error::Limit { kind, .. } if kind == expected), "{expected:?} : {error:?}");
        assert_eq!(left, 0, "l'extraction interrompue doit tout nettoyer");
    }
    let archive = open_bytes("a.zip", data);
    let limits = Limits { ratio_floor_bytes: MIB, ..base };
    let report = inspect(&archive, None, &guard(limits, &archive)).unwrap();
    assert!(report.findings.iter().any(|f| f.code == FindingCode::HighRatio));
}

#[test]
fn trop_de_fichiers() {
    let names: Vec<String> = (0..500).map(|i| format!("{i}.txt")).collect();
    let entries: Vec<_> = names.iter().map(|n| file(n, b"")).collect();
    let (error, left) = limited(raw_zip(&entries), Limits { max_entries: 100, ..Limits::default() });
    assert!(matches!(error, Error::Limit { kind: LimitKind::FileCount, .. }), "{error:?}");
    assert_eq!(left, 0);
}

#[test]
fn taille_mensongere() {
    // Le répertoire central annonce 1 octet : seul le compte réel doit faire foi.
    let mut data = bomb(8 * 1024 * 1024);
    let at = data.windows(4).rposition(|w| w == b"PK\x01\x02").unwrap();
    data[at + 24..at + 28].copy_from_slice(&1_u32.to_le_bytes());
    let archive = open_bytes("a.zip", data);
    let limits = Limits { max_total_bytes: 1024 * 1024, ..Limits::default() };
    let dir = tempfile::tempdir().unwrap();
    let options = ExtractOptions { limits, layout: Layout::Flat, ..ExtractOptions::to(dir.path()) };
    let written = match extract(&archive, &options, Control::default()) {
        Ok(report) => report.bytes,
        Err(_) => 0,
    };
    assert!(written <= 1024 * 1024);
}

#[test]
fn entrees_superposees() {
    // Deux entrées du répertoire central pointent sur les mêmes octets.
    let data = raw_zip(&[file("a", b"meme contenu"), file("b", b"meme contenu")]);
    let mut twisted = data.clone();
    let second = data.windows(4).rposition(|w| w == b"PK\x01\x02").unwrap();
    twisted[second + 42..second + 46].copy_from_slice(&0_u32.to_le_bytes());
    let archive = open_bytes("a.zip", twisted);
    let report = inspect(&archive, None, &guard(Limits::default(), &archive));
    let flagged = report.is_err()
        || report.unwrap().findings.iter().any(|f| {
            matches!(f.code, FindingCode::OverlappingEntries | FindingCode::InconsistentHeaders)
        });
    assert!(flagged);
}

#[test]
fn noms_trompeurs() {
    let data = raw_zip(&[
        file("facture.pdf.exe", b"MZ"),
        file("photo\u{202E}gpj.scr", b"MZ"),
        file("setup.exe", b"MZ"),
        file("src/app.js", b"//"),
    ]);
    let archive = open_bytes("a.zip", data);
    let found = inspect(&archive, None, &guard(Limits::default(), &archive)).unwrap().findings;
    let severity = |path: &str, code| found.iter().find(|f| f.path.as_deref() == Some(path) && f.code == code).map(|f| f.severity);
    assert_eq!(severity("facture.pdf.exe", FindingCode::DeceptiveExtension), Some(Severity::Danger));
    assert_eq!(severity("photo\u{202E}gpj.scr", FindingCode::HiddenDirection), Some(Severity::Danger));
    assert_eq!(severity("setup.exe", FindingCode::Executable), Some(Severity::Warning));
    assert_eq!(severity("src/app.js", FindingCode::Executable), Some(Severity::Info));
}

struct NoEvil;

impl ContentInspector for NoEvil {
    fn inspect(&self, entry: &Entry, file: &Path) -> ContentVerdict {
        assert!(file.exists());
        if entry.path.contains("mal") { ContentVerdict::Reject("test".into()) } else { ContentVerdict::Accept }
    }
}

#[test]
fn un_fichier_refuse_n_apparait_jamais() {
    let dir = tempfile::tempdir().unwrap();
    let options = ExtractOptions { inspector: Some(&NoEvil), layout: Layout::Flat, ..ExtractOptions::to(dir.path()) };
    let archive = open_bytes("a.zip", raw_zip(&[file("bien.txt", b"1"), file("mal.txt", b"2")]));
    let report = extract(&archive, &options, Control::default()).unwrap();
    assert_eq!(report.skipped[0].reason, SkipReason::RejectedByScanner);
    assert_eq!(snapshot(dir.path()).keys().collect::<Vec<_>>(), ["bien.txt"]);
}

#[cfg(windows)]
#[test]
fn marque_du_web_recopiee() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.zip");
    fs::write(&path, raw_zip(&[file("a.txt", b"x")])).unwrap();
    let mark = "[ZoneTransfer]\r\nZoneId=3\r\n";
    fs::write(dir.path().join("a.zip:Zone.Identifier"), mark).unwrap();
    let out = dir.path().join("out");
    extract(&open(&path), &ExtractOptions::to(&out), Control::default()).unwrap();
    assert_eq!(fs::read_to_string(out.join("a.txt:Zone.Identifier")).unwrap(), mark);
}

#[test]
fn sauvetage_d_un_zip_tronque() {
    let big = noise(5000, 3);
    let data = raw_zip(&[file("un.txt", b"premier"), file("deux.bin", &big), file("trois.txt", b"fin")]);
    let cut = data.windows(9).position(|w| w == b"trois.txt").unwrap() + 10;
    let source = kzip_core::Source::from_bytes("a.zip", data[..cut].to_vec());
    assert!(Archive::open(source.clone()).and_then(|a| a.list(None, &guard(Limits::default(), &a))).is_err());
    let out = kzip_core::create::MemoryOutput::default();
    let limits = kzip_core::Guard::new(Limits::default(), Control::default(), source.len());
    let report = salvage::salvage_zip(&source, Box::new(out.clone()), &limits).unwrap();
    assert_eq!(report.recovered, ["un.txt", "deux.bin"]);
    let fixed = open_bytes("b.zip", out.into_bytes());
    assert_eq!(fixed.read_entry(1, None, &guard(Limits::default(), &fixed), 1 << 20).unwrap(), big);
}

#[test]
fn contenu_altere_signale_sans_fichier_douteux() {
    let mut data = raw_zip(&[file("bon.txt", b"bon"), file("abime.txt", b"donnees")]);
    let at = data.windows(7).position(|w| w == b"donnees").unwrap();
    data[at] ^= 0xFF;
    let (dir, report) = contained("a.zip", data, Links::Block);
    assert_eq!(report.failures.len(), 1);
    assert_eq!(snapshot(&dir.path().join("cible")).keys().collect::<Vec<_>>(), ["bon.txt"]);
}

/// TAR « creux » : 1,5 Ko qui annoncent 8 Go de zéros, fabriqués par la bibliothèque.
fn sparse_tar() -> Vec<u8> {
    let mut data = raw_tar(&[("creux.bin", b'S', "", b"")]);
    let octal = b"77777777777";
    data[257..265].copy_from_slice(b"ustar  \0");
    data[386..397].copy_from_slice(octal);
    data[398..409].copy_from_slice(b"00000000000");
    data[483..494].copy_from_slice(octal);
    reseal(&mut data);
    data
}

fn reseal(data: &mut [u8]) {
    data[148..156].fill(b' ');
    let sum: u32 = data[..512].iter().map(|b| u32::from(*b)).sum();
    data[148..155].copy_from_slice(format!("{sum:06o}\0").as_bytes());
}

#[test]
fn tar_creux_arrete() {
    let limits = Limits { max_total_bytes: 1 << 20, ..Limits::default() };
    let archive = open_bytes("a.tar", sparse_tar());
    let error = archive.test(None, &guard(limits.clone(), &archive)).unwrap_err();
    assert!(matches!(error, Error::Limit { .. }), "{error}");
    let dir = tempfile::tempdir().unwrap();
    let options = ExtractOptions { limits, ..ExtractOptions::to(dir.path().join("cible")) };
    assert!(matches!(extract(&archive, &options, Control::default()), Err(Error::Limit { .. })));
}

#[test]
fn nom_tar_demesure_refuse() {
    let name = vec![b'a'; 8 << 20];
    let archive = open_bytes("a.tar", raw_tar(&[("long", b'L', "", &name), ("x", b'0', "", b"x")]));
    assert!(matches!(archive.list(None, &guard(Limits::default(), &archive)), Err(Error::Corrupt(_))));
}

#[test]
fn gros_fichiers_tar_laisses_de_cote() {
    // Le plafond des en-têtes ne doit pas gêner un gros fichier que l'on saute.
    let big = noise(9 << 20, 3);
    let archive = open_bytes("a.tar", raw_tar(&[("gros", b'0', "", &big), ("petit", b'0', "", b"ok")]));
    assert_eq!(archive.list(None, &guard(Limits::default(), &archive)).unwrap().len(), 2);
}

fn ar_header(name: &str, size: &str) -> Vec<u8> {
    format!("{name:<16}{:<12}{:<6}{:<6}{:<8}{size:<10}`\n", 0, 0, 0, "644").into_bytes()
}

#[test]
fn ar_mensonger_refuse() {
    for (name, size) in [("/99999999", "0"), ("//", "9999999999"), ("#1/9999999999", "4")] {
        let data = [b"!<arch>\n".to_vec(), ar_header(name, size), b"abcd".to_vec()].concat();
        let archive = open_bytes("a.ar", data);
        let error = archive.list(None, &guard(Limits::default(), &archive)).unwrap_err();
        assert!(matches!(error, Error::Corrupt(_)), "{name} : {error}");
    }
}

/// LHA de niveau 0 dont la méthode est inconnue.
#[test]
fn lha_inconnu_jamais_vide() {
    let name = b"outil.exe";
    let mut header = vec![0, 0];
    header.extend(b"-lh2-");
    header.extend(4_u32.to_le_bytes());
    header.extend(4_u32.to_le_bytes());
    header.extend([0, 0, 0x21, 0x5A, 0x20, 0, name.len() as u8]);
    header.extend(name);
    header.extend([0, 0]);
    header[0] = (header.len() - 2) as u8;
    header[1] = header[2..].iter().fold(0, |s: u8, b| s.wrapping_add(*b));
    header.extend(b"MZ\0\0\0");
    let archive = open_bytes("a.lzh", header);
    let report = archive.test(None, &guard(Limits::default(), &archive)).unwrap();
    assert_eq!((report.files, report.failures.len()), (0, 1));
    assert_eq!(report.failures[0].code, "unsupported_feature");
}

#[test]
fn modifier_ne_perd_rien_en_silence() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.tar");
    let data = raw_tar(&[("a.txt", b'0', "", b"contenu"), ("b.txt", b'1', "a.txt", b"")]);
    fs::write(&path, &data).unwrap();
    let write = kzip_core::create::WriteOptions::default();
    let edit = |plan: &EditPlan| kzip_core::edit::edit(&path, &write, plan, &Limits::default(), &Control::default());
    let plan = EditPlan { rename: vec![("a.txt".into(), "c.txt".into())], ..EditPlan::default() };
    assert!(matches!(edit(&plan), Err(Error::WouldLose { count: 1, .. })));
    assert_eq!(fs::read(&path).unwrap(), data, "l'archive ne doit pas avoir changé");
    let done = edit(&EditPlan { accept_losses: true, ..plan }).unwrap();
    assert_eq!(done.skipped, ["b.txt"]);
}
