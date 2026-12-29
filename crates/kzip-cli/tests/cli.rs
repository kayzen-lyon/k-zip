use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};

fn kzip(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_kzip")).current_dir(dir).args(args).output().unwrap()
}

fn code(output: &Output) -> i32 {
    output.status.code().unwrap()
}

#[test]
fn parcours_complet() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    fs::create_dir(d.join("docs")).unwrap();
    fs::write(d.join("docs/a.txt"), "bonjour".repeat(100)).unwrap();
    fs::write(d.join("docs/b.txt"), "bonjour".repeat(100)).unwrap();

    assert_eq!(code(&kzip(d, &["create", "a.zip", "docs", "--verify"])), 0);
    assert_eq!(code(&kzip(d, &["create", "a.zip", "docs"])), 1, "ne remplace pas sans demande");
    assert_eq!(code(&kzip(d, &["test", "a.zip"])), 0);
    let list = kzip(d, &["--json", "list", "a.zip"]);
    let entries: serde_json::Value = serde_json::from_slice(&list.stdout).unwrap();
    assert!(entries.as_array().unwrap().iter().any(|e| e["path"] == "docs/a.txt"));

    assert_eq!(code(&kzip(d, &["convert", "a.zip", "b.tar.zst"])), 0);
    assert_eq!(code(&kzip(d, &["extract", "b.tar.zst", "-o", "un", "--no-scan", "docs/a.txt"])), 0);
    assert!(d.join("un/docs/a.txt").exists() && !d.join("un/docs/b.txt").exists());
    assert_eq!(code(&kzip(d, &["edit", "a.zip", "--remove", "docs/b.txt"])), 0);
    let groups = kzip(d, &["--json", "duplicates", "docs"]);
    let groups: serde_json::Value = serde_json::from_slice(&groups.stdout).unwrap();
    assert_eq!(groups[0]["files"].as_array().unwrap().len(), 2);
    assert_eq!(code(&kzip(d, &["create", "a.inconnu", "docs"])), 1);
    assert_eq!(code(&kzip(d, &["create"])), 2);
}

#[test]
fn mot_de_passe_par_l_entree_standard() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    fs::write(d.join("a.txt"), "secret").unwrap();
    let run = |args: &[&str], password: &str| {
        let mut child = Command::new(env!("CARGO_BIN_EXE_kzip"))
            .current_dir(d)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        child.stdin.take().unwrap().write_all(password.as_bytes()).unwrap();
        child.wait().unwrap().code().unwrap()
    };
    assert_eq!(run(&["create", "a.7z", "a.txt", "--password-stdin", "--hide-names"], "clé\n"), 0);
    assert_eq!(run(&["test", "a.7z", "--password-stdin"], "clé\n"), 0);
    assert_eq!(run(&["test", "a.7z", "--password-stdin"], "faux\n"), 1);
    assert_eq!(code(&kzip(d, &["list", "a.7z"])), 1);
}
