use kzip_core::create::{MemoryOutput, Meta, WriteOptions, writer};
use kzip_core::extract::{ExtractOptions, SkipReason, extract};
use kzip_core::inspect::FindingCode;
use kzip_core::{Archive, Control, Limits, Source};
use kzip_security::{Options, Outcome, Report, ScanBeforeWrite, Scanner, ScannerInfo, Verdict, analyze};

/// Antivirus de test : tout fichier contenant « VIRUS » est une menace.
struct Fake;

impl Scanner for Fake {
    fn info(&self) -> ScannerInfo {
        ScannerInfo { id: "test".into(), name: "Test".into() }
    }
    fn scan(&self, _: &str, data: &[u8]) -> Outcome {
        if data.windows(5).any(|w| w == b"VIRUS") {
            Outcome::Threat("Test.Virus".into())
        } else {
            Outcome::NothingFound
        }
    }
}

struct Mute;

impl Scanner for Mute {
    fn info(&self) -> ScannerInfo {
        ScannerInfo { id: "muet".into(), name: "Muet".into() }
    }
    fn scan(&self, _: &str, _: &[u8]) -> Outcome {
        Outcome::Unavailable("éteint".into())
    }
}

fn zip(files: &[(&str, &[u8])], password: Option<&str>) -> Vec<u8> {
    let out = MemoryOutput::default();
    let options = WriteOptions { password: password.map(Into::into), ..WriteOptions::default() };
    let mut w = writer(Box::new(out.clone()), &options).unwrap();
    for (path, data) in files {
        let meta = Meta { path: (*path).into(), size: Some(data.len() as u64), ..Meta::default() };
        w.file(&meta, &mut &data[..]).unwrap();
    }
    w.finish().unwrap();
    out.into_bytes()
}

fn run(data: Vec<u8>, scanners: Vec<Box<dyn Scanner>>, password: Option<&str>) -> Report {
    let archive = Archive::open(Source::from_bytes("a.zip", data)).unwrap();
    let options = Options { password: password.map(Into::into), limits: Limits::strict(), scanners: &scanners };
    analyze(&archive, &options, &Control::default())
}

fn fake() -> Vec<Box<dyn Scanner>> {
    vec![Box::new(Fake)]
}

#[test]
fn les_six_etats() {
    let clean = zip(&[("a.txt", b"rien")], None);
    assert_eq!(run(clean.clone(), fake(), None).verdict, Verdict::Clean);
    assert_eq!(run(clean.clone(), vec![], None).verdict, Verdict::Unavailable);
    assert_eq!(run(clean, vec![Box::new(Mute)], None).verdict, Verdict::Unavailable);
    assert_eq!(run(zip(&[("a", b"un VIRUS")], None), fake(), None).verdict, Verdict::Malicious);
    assert_eq!(run(zip(&[("facture.pdf.exe", b"x")], None), fake(), None).verdict, Verdict::Suspicious);
    let locked = zip(&[("a.txt", b"un VIRUS")], Some("cle"));
    assert_eq!(run(locked.clone(), fake(), None).verdict, Verdict::Encrypted);
    assert_eq!(run(locked, fake(), Some("cle")).verdict, Verdict::Malicious);
    let mut broken = zip(&[("a.txt", &[7; 5000])], None);
    broken.truncate(60);
    assert_eq!(run(broken, fake(), None).verdict, Verdict::Error);
}

#[test]
fn archives_imbriquees() {
    let inner = zip(&[("fond.txt", b"un VIRUS")], None);
    let middle = zip(&[("milieu.zip", &inner)], None);
    let report = run(zip(&[("dehors.zip", &middle)], None), fake(), None);
    assert_eq!(report.verdict, Verdict::Malicious);
    let path = report.findings[0].path.clone().unwrap();
    assert_eq!(path, "dehors.zip › milieu.zip › fond.txt");
}

#[test]
fn poupees_russes() {
    let nested = (0..6).fold(zip(&[("x", b"x")], None), |inner, _| zip(&[("n.zip", &inner)], None));
    let report = run(nested, fake(), None);
    assert!(report.findings.iter().any(|f| f.code == FindingCode::NestedTooDeep));
}

#[test]
fn une_menace_n_est_jamais_ecrite() {
    let dir = tempfile::tempdir().unwrap();
    let archive = Archive::open(Source::from_bytes("a.zip", zip(&[("bon", b"ok"), ("mal", b"VIRUS")], None))).unwrap();
    let scanners = fake();
    let inspector = ScanBeforeWrite { scanners: &scanners };
    let options = ExtractOptions { inspector: Some(&inspector), ..ExtractOptions::to(dir.path()) };
    let report = extract(&archive, &options, Control::default()).unwrap();
    assert_eq!(report.files, 1);
    assert_eq!(report.skipped[0].reason, SkipReason::RejectedByScanner);
}

/// Fichier de test inoffensif reconnu par tous les antivirus, écrit en deux morceaux
/// pour que ce fichier source ne soit pas lui-même signalé.
#[cfg(windows)]
#[test]
fn antivirus_de_windows() {
    let Some(amsi) = kzip_security::Amsi::new() else { return eprintln!("AMSI absent") };
    let sample = ["X5O!P%@AP[4\\PZX54(P^)7CC)7}$EICAR-STANDARD-", "ANTIVIRUS-TEST-FILE!$H+H*"].concat();
    match amsi.scan("test.txt", sample.as_bytes()) {
        Outcome::Unavailable(why) => eprintln!("antivirus muet : {why}"),
        outcome => {
            assert!(matches!(outcome, Outcome::Threat(_)));
            assert_eq!(amsi.scan("bon.txt", b"bonjour"), Outcome::NothingFound);
        }
    }
}

/// Une archive imbriquée illisible, ou trop profonde, interdit de conclure « sain ».
#[test]
fn incomplet_n_est_jamais_sain() {
    let inner = zip(&[("a.txt", b"rien")], None);
    let broken = zip(&[("casse.zip", &inner[..inner.len() - 30])], None);
    assert_ne!(run(broken, fake(), None).verdict, Verdict::Clean);
    let deep = (0..6).fold(inner, |data, _| zip(&[("poupee.zip", &data)], None));
    assert_ne!(run(deep, fake(), None).verdict, Verdict::Clean);
}

#[test]
fn ecrit_sans_controle_est_compte() {
    let archive = Archive::open(Source::from_bytes("a.zip", zip(&[("a.txt", b"rien")], None))).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let count = |scanners: Vec<Box<dyn Scanner>>, name: &str| {
        let inspector = ScanBeforeWrite { scanners: &scanners };
        let options = ExtractOptions { inspector: Some(&inspector), ..ExtractOptions::to(dir.path().join(name)) };
        extract(&archive, &options, Control::default()).unwrap().not_scanned
    };
    assert_eq!((count(fake(), "un"), count(vec![Box::new(Mute)], "deux")), (0, 1));
}
