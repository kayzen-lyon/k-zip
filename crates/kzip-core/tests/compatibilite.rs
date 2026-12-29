//! Compatibilité avec d'autres outils : `tar` (libarchive, présent dans Windows et
//! macOS) et Python. Un outil absent fait passer le test en le signalant.

mod common;

use common::*;
use kzip_core::create::{WriteOptions, ZipMethod, format_from_name};
use kzip_core::extract::{ExtractOptions, extract};
use kzip_core::inputs::CreateOptions;
use kzip_core::Control;
use std::fs;
use std::path::Path;
use std::process::Command;

fn bsdtar() -> Option<Command> {
    let candidates = ["C:\\Windows\\System32\\tar.exe", "bsdtar"];
    candidates.iter().find_map(|name| {
        let out = Command::new(name).arg("--version").output().ok()?;
        String::from_utf8_lossy(&out.stdout).contains("libarchive").then(|| Command::new(name))
    })
}

fn ascii_sample(root: &Path) -> std::path::PathBuf {
    let base = root.join("dossier");
    fs::create_dir_all(base.join("sous")).unwrap();
    fs::write(base.join("a.txt"), "bonjour\n".repeat(1000)).unwrap();
    fs::write(base.join("sous/b.bin"), noise(200_000, 11)).unwrap();
    base
}

#[test]
fn nos_archives_lues_par_libarchive() {
    let dir = tempfile::tempdir().unwrap();
    let input = ascii_sample(dir.path());
    for name in ["a.zip", "a.7z", "a.tar", "a.tar.gz", "a.tar.bz2"] {
        let Some(mut tar) = bsdtar() else { return eprintln!("libarchive absent") };
        let path = dir.path().join(name);
        let write = WriteOptions { format: format_from_name(name).unwrap(), ..WriteOptions::default() };
        pack(&input, &path, &CreateOptions { write, ..CreateOptions::default() });
        let out = dir.path().join(format!("out-{name}"));
        fs::create_dir(&out).unwrap();
        let done = tar.current_dir(&out).arg("-xf").arg(&path).output().unwrap();
        let message = String::from_utf8_lossy(&done.stderr);
        if message.contains("codec is unsupported") {
            eprintln!("{name} : ce libarchive est compilé sans LZMA");
            continue;
        }
        assert!(done.status.success(), "{name} : {message}");
        assert_eq!(snapshot(&out.join("dossier")), snapshot(&input), "{name}");
    }
}

fn seven_zip() -> Option<Command> {
    ["C:\\Program Files\\7-Zip\\7z.exe", "7zz", "7z"]
        .iter()
        .find(|name| Command::new(name).output().is_ok())
        .map(Command::new)
}

#[test]
fn nos_archives_lues_par_7zip() {
    let dir = tempfile::tempdir().unwrap();
    let input = sample(dir.path());
    let secret = Some("motdepasse".to_owned());
    let base = WriteOptions::default();
    let with = |name: &str| WriteOptions { format: format_from_name(name).unwrap(), ..base.clone() };
    let cases = [
        ("a.7z", with("a.7z")),
        ("copie.7z", WriteOptions { level: 0, ..with("a.7z") }),
        ("chiffre.7z", WriteOptions { password: secret.clone(), encrypt_names: true, ..with("a.7z") }),
        ("a.zip", with("a.zip")),
        ("chiffre.zip", WriteOptions { password: secret, ..with("a.zip") }),
        ("xz.zip", WriteOptions { zip_method: ZipMethod::Xz, ..with("a.zip") }),
        ("a.tar", with("a.tar")),
    ];
    for (name, write) in cases {
        let Some(mut tool) = seven_zip() else { return eprintln!("7-Zip absent") };
        let path = dir.path().join(name);
        pack(&input, &path, &CreateOptions { write, ..CreateOptions::default() });
        let out = dir.path().join(format!("7z-{name}"));
        let mut target = std::ffi::OsString::from("-o");
        target.push(&out);
        let done = tool.args(["x", "-y", "-pmotdepasse"]).arg(&path).arg(target).output().unwrap();
        assert!(done.status.success(), "{name} : {}", String::from_utf8_lossy(&done.stderr));
        let (found, expected) = (snapshot(&out.join("Dossier été")), snapshot(&input));
        // Les noms d'abord, en clair : un accent décomposé se voit dans le message.
        let names = |s: &std::collections::BTreeMap<String, _>| s.keys().map(|k| k.escape_unicode().to_string()).collect::<Vec<_>>();
        assert_eq!(names(&found), names(&expected), "{name}");
        assert!(found == expected, "{name} : contenu différent");
    }
}

/// Ces formats s'ouvrent en deux temps dans 7-Zip : on y vérifie la somme de contrôle.
#[test]
fn flux_controles_par_7zip() {
    let dir = tempfile::tempdir().unwrap();
    let input = ascii_sample(dir.path());
    for name in ["a.tar.gz", "a.tar.bz2", "a.tar.xz"] {
        let Some(mut tool) = seven_zip() else { return eprintln!("7-Zip absent") };
        let path = dir.path().join(name);
        let write = WriteOptions { format: format_from_name(name).unwrap(), ..WriteOptions::default() };
        pack(&input, &path, &CreateOptions { write, ..CreateOptions::default() });
        assert!(tool.arg("t").arg(&path).output().unwrap().status.success(), "{name}");
    }
}

#[test]
fn archives_de_7zip_lues_par_nous() {
    let dir = tempfile::tempdir().unwrap();
    let input = ascii_sample(dir.path());
    let cases: [(&str, &[&str]); 8] = [
        ("lzma2.7z", &[]),
        ("ppmd.7z", &["-m0=PPMd"]),
        ("bzip2.7z", &["-m0=BZip2"]),
        ("cache.7z", &["-pmotdepasse", "-mhe=on"]),
        ("d64.zip", &["-mm=Deflate64"]),
        ("lzma.zip", &["-mm=LZMA"]),
        ("aes.zip", &["-pmotdepasse", "-mem=AES256"]),
        ("ancien.zip", &["-pmotdepasse", "-mem=ZipCrypto"]),
    ];
    for (name, args) in cases {
        let Some(mut tool) = seven_zip() else { return eprintln!("7-Zip absent") };
        let path = dir.path().join(name);
        let done = tool.arg("a").args(args).arg(&path).arg(&input).output().unwrap();
        assert!(done.status.success(), "{name}");
        let out = dir.path().join(format!("nous-{name}"));
        let options = ExtractOptions { password: Some("motdepasse".into()), ..ExtractOptions::to(&out) };
        let report = extract(&open(&path), &options, Control::default()).unwrap_or_else(|e| panic!("{name} : {e}"));
        assert!(report.is_clean(), "{name} : {report:?}");
        assert_eq!(snapshot(&out.join("dossier")), snapshot(&input), "{name}");
    }
}

#[test]
fn archives_de_libarchive_lues_par_nous() {
    let dir = tempfile::tempdir().unwrap();
    let input = ascii_sample(dir.path());
    let cases = [
        ("a.zip", "zip"), ("a.7z", "7zip"), ("a.tar", "pax"), ("b.tar", "gnutar"), ("a.cpio", "newc"), ("a.iso", "iso9660"),
    ];
    for (name, format) in cases {
        let Some(mut tar) = bsdtar() else { return eprintln!("libarchive absent") };
        let path = dir.path().join(name);
        let done = tar.current_dir(dir.path()).args(["--format", format, "-cf"]).arg(&path).arg("dossier").output().unwrap();
        if !done.status.success() {
            eprintln!("{format} : non produit ici ({})", String::from_utf8_lossy(&done.stderr));
            continue;
        }
        let out = dir.path().join(format!("out-{name}"));
        let report = extract(&open(&path), &ExtractOptions::to(&out), Control::default()).unwrap();
        assert!(report.is_clean(), "{name} : {report:?}");
        assert_eq!(snapshot(&out.join("dossier")), snapshot(&input), "{name}");
    }
}

/// Python 3.14 lit aussi le ZIP en Zstandard ; les versions plus anciennes, non.
#[test]
fn zip_lu_par_python() {
    let dir = tempfile::tempdir().unwrap();
    let input = sample(dir.path());
    let script = "import sys,zipfile\nz=zipfile.ZipFile(sys.argv[1])\nassert z.testzip() is None\nprint(len([i for i in z.infolist() if not i.is_dir()]))\nassert any('é' in n for n in z.namelist())";
    let python = if cfg!(windows) { "python" } else { "python3" };
    let modern = Command::new(python).args(["-c", "import compression.zstd"]).output();
    let Ok(modern) = modern else { return eprintln!("Python absent") };
    let mut methods = vec![ZipMethod::Deflate, ZipMethod::Bzip2];
    if modern.status.success() {
        methods.push(ZipMethod::Zstd);
    }
    for zip_method in methods {
        let path = dir.path().join(format!("{zip_method:?}.zip"));
        let write = WriteOptions { zip_method, ..WriteOptions::default() };
        pack(&input, &path, &CreateOptions { write, ..CreateOptions::default() });
        let done = Command::new(python).args(["-X", "utf8", "-c", script]).arg(&path).output().unwrap();
        assert!(done.status.success(), "{zip_method:?} {}", String::from_utf8_lossy(&done.stderr));
        assert_eq!(String::from_utf8_lossy(&done.stdout).trim(), "4");
    }
}

#[cfg(windows)]
#[test]
fn cab_de_windows() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("a.txt");
    fs::write(&source, "bonjour\n".repeat(3000)).unwrap();
    for compress in ["MSZIP", "LZX"] {
        let path = dir.path().join(format!("{compress}.cab"));
        let done = Command::new("makecab")
            .args(["/D", &format!("CompressionType={compress}")])
            .arg(&source)
            .arg(&path)
            .output()
            .unwrap();
        assert!(done.status.success());
        let archive = open(&path);
        let data = archive.read_entry(0, None, &guard(kzip_core::Limits::default(), &archive), 1 << 20).unwrap();
        assert_eq!(data, fs::read(&source).unwrap(), "{compress}");
    }
}
