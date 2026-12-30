use crate::content;
use crate::scanner::{Outcome, Scanner, ScannerInfo, Verdict};
use kzip_core::formats::{Flow, Sink};
use kzip_core::inspect::{self, Finding, FindingCode, Severity, Summary};
use kzip_core::{Archive, Control, Entry, Error, Guard, LimitKind, Limits, Phase, Progress, Result, Source};
use serde::Serialize;
use std::io::Read;

/// Un fichier plus gros n'est lu qu'en partie : ses premiers octets donnent son type.
const MAX_READ: u64 = 128 * 1024 * 1024;

#[derive(Default)]
pub struct Options<'a> {
    pub password: Option<String>,
    pub limits: Limits,
    pub scanners: &'a [Box<dyn Scanner>],
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub verdict: Verdict,
    pub label: String,
    pub summary: Option<Summary>,
    pub findings: Vec<Finding>,
    pub scanners: Vec<ScannerInfo>,
    /// Fichiers lus en entier et soumis à un antivirus qui a répondu.
    pub scanned: u64,
    /// Fichiers qu'aucun antivirus n'a pu contrôler.
    pub not_scanned: u64,
    /// Constats retirés de la liste par `capped`. Le verdict, lui, tient compte de tous.
    pub omitted_findings: u64,
    pub error: Option<String>,
}

/// Longueur gardée d'un chemin ou d'un détail dans un rapport borné.
const MAX_TEXT: usize = 300;

impl Report {
    /// Rapport de taille bornée, pour un échange entre logiciels. Les constats sont déjà triés :
    /// les plus graves restent, et le nombre de ceux qui manquent est dit.
    pub fn capped(mut self, max: usize) -> Self {
        self.omitted_findings += self.findings.len().saturating_sub(max) as u64;
        self.findings.truncate(max);
        for finding in &mut self.findings {
            for text in [&mut finding.path, &mut finding.detail].into_iter().flatten() {
                if let Some((end, _)) = text.char_indices().nth(MAX_TEXT) {
                    text.truncate(end);
                    text.push('…');
                }
            }
        }
        self
    }
}

struct State<'a> {
    options: &'a Options<'a>,
    control: Control,
    guard: &'a Guard,
    findings: Vec<Finding>,
    scanned: u64,
    not_scanned: u64,
    encrypted: bool,
    unavailable: bool,
    /// Une partie de l'archive n'a pas pu être ouverte : « sain » est exclu.
    incomplete: bool,
}

/// Analyse complète : structure, contenu, archives imbriquées, antivirus.
///
/// Ne renvoie jamais d'erreur : une analyse ratée est un résultat, et il se montre.
pub fn analyze(archive: &Archive, options: &Options, control: &Control) -> Report {
    let len = archive.source().len();
    let guard = Guard::new(options.limits.clone(), control.clone(), len);
    let mut state = State {
        options,
        control: control.clone(),
        guard: &guard,
        findings: Vec::new(),
        scanned: 0,
        not_scanned: 0,
        encrypted: false,
        unavailable: options.scanners.is_empty(),
        incomplete: false,
    };
    let outcome = state.open(archive, "", 0);
    state.conclude(outcome)
}

impl State<'_> {
    fn open(&mut self, archive: &Archive, prefix: &str, depth: u32) -> Result<Summary> {
        let password = self.options.password.as_deref();
        let listing = Guard::new(self.options.limits.clone(), self.control.clone(), archive.source().len());
        let found = inspect::inspect(archive, password, &listing)?;
        // Ce qui précède l'archive n'est lu par personne. Imbriquée, elle a déjà été lue en entier.
        self.incomplete |= depth == 0 && found.findings.iter().any(|f| f.code == FindingCode::PrefixData);
        self.findings.extend(found.findings.into_iter().map(|f| {
            let path = f.path.map(|p| format!("{prefix}{p}"));
            Finding { path, ..f }
        }));
        // Sans mot de passe, on contrôle au moins les fichiers restés en clair.
        let locked = password.is_none();
        self.encrypted |= locked && found.summary.encrypted;
        let mut walker = Walker { state: self, prefix, depth };
        let guard = walker.state.guard;
        archive.read(password, guard, &|e| e.is_file() && !(locked && e.encrypted), &mut walker)?;
        Ok(found.summary)
    }

    fn scan(&mut self, path: &str, data: &[u8]) {
        let mut answered = false;
        for scanner in self.options.scanners {
            if data.len() as u64 > scanner.max_bytes() {
                continue;
            }
            match scanner.scan(path, data) {
                Outcome::NothingFound => answered = true,
                Outcome::Threat(name) => {
                    answered = true;
                    self.findings.push(Finding::at(FindingCode::Malware, Severity::Danger, path).with(name));
                }
                Outcome::Unavailable(_) => {}
            }
        }
        if answered { self.scanned += 1 } else { self.not_scanned += 1 }
    }

    fn nested(&mut self, path: &str, data: Vec<u8>, depth: u32) -> Result<()> {
        if depth >= self.options.limits.max_nesting {
            self.findings.push(Finding::at(FindingCode::NestedTooDeep, Severity::Warning, path));
            self.incomplete = true;
            return Ok(());
        }
        let name = path.rsplit('/').next().unwrap_or(path).to_owned();
        let inner = Archive::open(Source::from_bytes(name, data))
            .and_then(|a| self.open(&a, &format!("{path} › "), depth + 1));
        match inner {
            Ok(_) => {
                self.findings.push(Finding::at(FindingCode::NestedArchive, Severity::Info, path));
                Ok(())
            }
            Err(Error::PasswordRequired | Error::BadPassword) => {
                self.encrypted = true;
                self.findings.push(Finding::at(FindingCode::Encrypted, Severity::Info, path));
                Ok(())
            }
            Err(error) if error.is_fatal() => Err(error),
            Err(error) => {
                let finding = Finding::at(FindingCode::Unreadable, Severity::Info, path);
                self.findings.push(finding.with(error.to_string()));
                self.incomplete = true;
                Ok(())
            }
        }
    }

    fn conclude(mut self, outcome: Result<Summary>) -> Report {
        let (summary, error) = match outcome {
            Ok(summary) => (Some(summary), None),
            Err(Error::PasswordRequired | Error::BadPassword) => {
                self.encrypted = true;
                (None, None)
            }
            Err(error @ Error::Limit { kind: LimitKind::Duration, .. }) => {
                // Trop long n'est pas dangereux : l'analyse est seulement inachevée.
                self.findings.push(Finding::new(FindingCode::Unreadable, Severity::Info).with(error.to_string()));
                self.incomplete = true;
                (None, None)
            }
            Err(error @ Error::Limit { .. }) => {
                // Une archive qui dépasse les plafonds est en soi un signal.
                self.findings.push(Finding::new(FindingCode::HighRatio, Severity::Danger).with(error.to_string()));
                (None, None)
            }
            Err(error) => (None, Some(error.to_string())),
        };
        self.findings.sort_by_key(|f| std::cmp::Reverse((f.code == FindingCode::Malware, f.severity)));
        let verdict = self.verdict(error.is_some());
        Report {
            verdict,
            label: verdict.label().to_owned(),
            summary,
            scanners: self.options.scanners.iter().map(|s| s.info()).collect(),
            findings: self.findings,
            scanned: self.scanned,
            not_scanned: self.not_scanned,
            omitted_findings: 0,
            error,
        }
    }

    /// Du plus grave au moins grave : on n'annonce « sain » que si tout a été contrôlé.
    fn verdict(&self, failed: bool) -> Verdict {
        if self.findings.iter().any(|f| f.code == FindingCode::Malware) {
            Verdict::Malicious
        } else if self.findings.iter().any(|f| f.severity == Severity::Danger) {
            Verdict::Suspicious
        } else if failed {
            Verdict::Error
        } else if self.encrypted {
            Verdict::Encrypted
        } else if self.unavailable || self.incomplete || self.not_scanned > 0 || self.scanned == 0 {
            Verdict::Unavailable
        } else {
            Verdict::Clean
        }
    }
}

struct Walker<'s, 'a> {
    state: &'s mut State<'a>,
    prefix: &'s str,
    depth: u32,
}

impl Sink for Walker<'_, '_> {
    fn entry(&mut self, entry: &Entry, data: &mut dyn Read) -> Result<Flow> {
        let path = format!("{}{}", self.prefix, entry.path);
        self.state.control.report(&Progress {
            phase: Phase::Scanning,
            current: path.clone(),
            done_bytes: self.state.guard.produced(),
            total_bytes: 0,
            done_files: self.state.scanned + self.state.not_scanned,
        });
        let max = MAX_READ.min(self.state.options.limits.max_memory_bytes);
        let mut content = Vec::new();
        if let Err(error) = data.take(max + 1).read_to_end(&mut content) {
            return self.failed(entry, error.into());
        }
        self.state.findings.extend(content::findings(&path, &content));
        if content.len() as u64 > max {
            self.state.not_scanned += 1;
            return Ok(Flow::Continue);
        }
        self.state.scan(&path, &content);
        if content::is_nested_archive(&path, &content) {
            self.state.nested(&path, content, self.depth)?;
        }
        Ok(Flow::Continue)
    }

    fn failed(&mut self, entry: &Entry, error: Error) -> Result<Flow> {
        let error = self.state.guard.explain(error);
        if error.is_fatal() {
            return Err(error);
        }
        let path = format!("{}{}", self.prefix, entry.path);
        self.state.not_scanned += 1;
        self.state
            .findings
            .push(Finding::at(FindingCode::Unreadable, Severity::Warning, &path).with(error.to_string()));
        Ok(Flow::Continue)
    }
}
