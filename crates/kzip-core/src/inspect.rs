//! Inspection de la structure d'une archive, sans rien extraire.

use crate::formats::Quirk;
use crate::paths::{self, PathIssue};
use crate::{Archive, Entry, EntryKind, Format, Guard, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    Info,
    Warning,
    Danger,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FindingCode {
    PathTraversal,
    AbsolutePath,
    ReservedName,
    InvalidName,
    HiddenDirection,
    LinkEscapes,
    Link,
    SpecialFile,
    NameCollision,
    DeceptiveExtension,
    Executable,
    ElevatedRights,
    HighRatio,
    OverlappingEntries,
    InconsistentHeaders,
    HiddenDuplicates,
    PrefixData,
    Encrypted,
    // Trouvailles qui demandent de lire le contenu (crate kzip-security).
    TypeMismatch,
    OfficeMacro,
    NestedArchive,
    NestedTooDeep,
    Unreadable,
    Malware,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Finding {
    pub code: FindingCode,
    pub severity: Severity,
    /// Chemin concerné, dans l'archive.
    pub path: Option<String>,
    pub detail: Option<String>,
}

impl Finding {
    pub fn new(code: FindingCode, severity: Severity) -> Self {
        Self { code, severity, path: None, detail: None }
    }

    pub fn at(code: FindingCode, severity: Severity, path: &str) -> Self {
        Self { path: Some(path.to_owned()), ..Self::new(code, severity) }
    }

    pub fn with(self, detail: impl Into<String>) -> Self {
        Self { detail: Some(detail.into()), ..self }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub format: Format,
    pub label: String,
    pub files: u64,
    pub directories: u64,
    pub archive_bytes: u64,
    /// Somme des tailles annoncées. `None` si le format ne les donne pas toutes.
    pub declared_bytes: Option<u64>,
    pub encrypted: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Inspection {
    pub summary: Summary,
    pub entries: Vec<Entry>,
    pub findings: Vec<Finding>,
}

pub fn inspect(archive: &Archive, password: Option<&str>, guard: &Guard) -> Result<Inspection> {
    let entries = archive.list(password, guard)?;
    let summary = summarize(archive, &entries);
    let mut findings = structure_findings(&summary, &entries, guard);
    // Un doute sur la structure ne doit pas empêcher de montrer le contenu.
    findings.extend(archive.quirks().unwrap_or_default().into_iter().map(quirk_finding));
    findings.sort_by_key(|f| std::cmp::Reverse(f.severity));
    Ok(Inspection { summary, entries, findings })
}

fn summarize(archive: &Archive, entries: &[Entry]) -> Summary {
    let files = entries.iter().filter(|e| e.is_file());
    Summary {
        format: archive.format(),
        label: archive.format().label(),
        files: files.clone().count() as u64,
        directories: entries.iter().filter(|e| e.is_dir()).count() as u64,
        archive_bytes: archive.source().len(),
        declared_bytes: files
            .map(|e| e.size)
            .try_fold(0_u64, |total, size| size.map(|s| total.saturating_add(s))),
        encrypted: entries.iter().any(|e| e.encrypted),
    }
}

fn quirk_finding(quirk: Quirk) -> Finding {
    match quirk {
        Quirk::OverlappingEntries => Finding::new(FindingCode::OverlappingEntries, Severity::Danger),
        Quirk::InconsistentHeaders => Finding::new(FindingCode::InconsistentHeaders, Severity::Warning),
        Quirk::HiddenDuplicates => Finding::new(FindingCode::HiddenDuplicates, Severity::Warning),
        Quirk::PrefixData => Finding::new(FindingCode::PrefixData, Severity::Info),
    }
}

fn structure_findings(summary: &Summary, entries: &[Entry], guard: &Guard) -> Vec<Finding> {
    let mut findings = Vec::new();
    let mut seen: HashMap<String, usize> = HashMap::new();
    for entry in entries {
        entry_findings(entry, &mut findings);
        if !entry.is_dir() {
            let key = paths::clean(&entry.path, true).collision_key();
            if seen.insert(key, entry.index).is_some() {
                findings.push(Finding::at(FindingCode::NameCollision, Severity::Warning, &entry.path));
            }
        }
    }
    let limits = guard.limits();
    if let Some(total) = summary.declared_bytes
        && total > limits.ratio_floor_bytes
        && total / summary.archive_bytes.max(1) > limits.max_ratio
    {
        let ratio = total / summary.archive_bytes.max(1);
        findings.push(Finding::new(FindingCode::HighRatio, Severity::Danger).with(ratio.to_string()));
    }
    if summary.encrypted {
        findings.push(Finding::new(FindingCode::Encrypted, Severity::Info));
    }
    findings
}

fn entry_findings(entry: &Entry, findings: &mut Vec<Finding>) {
    let clean = paths::clean(&entry.path, true);
    for issue in &clean.issues {
        let (code, severity) = match issue {
            PathIssue::Traversal => (FindingCode::PathTraversal, Severity::Danger),
            PathIssue::Absolute => (FindingCode::AbsolutePath, Severity::Warning),
            PathIssue::BidiControl => (FindingCode::HiddenDirection, Severity::Danger),
            PathIssue::ReservedName => (FindingCode::ReservedName, Severity::Warning),
            PathIssue::Empty if entry.is_dir() => continue,
            PathIssue::InvalidCharacter
            | PathIssue::ControlCharacter
            | PathIssue::TooLong
            | PathIssue::Empty => (FindingCode::InvalidName, Severity::Info),
        };
        findings.push(Finding::at(code, severity, &entry.path));
    }
    match entry.kind {
        EntryKind::Symlink | EntryKind::Hardlink => {
            let target = entry.link_target.clone().unwrap_or_default();
            let safe = entry.kind == EntryKind::Hardlink
                && paths::clean(&target, true).blocked().is_none()
                || paths::link_stays_inside(&clean, &target);
            let (code, severity) = if safe {
                (FindingCode::Link, Severity::Info)
            } else {
                (FindingCode::LinkEscapes, Severity::Danger)
            };
            findings.push(Finding::at(code, severity, &entry.path).with(target));
        }
        EntryKind::Special => {
            findings.push(Finding::at(FindingCode::SpecialFile, Severity::Warning, &entry.path));
        }
        EntryKind::File => name_findings(entry, findings),
        EntryKind::Directory => {}
    }
}

/// Extensions que Windows, macOS ou Linux exécutent d'un double-clic.
const EXECUTABLE: &[&str] = &[
    "exe", "com", "scr", "pif", "msi", "msix", "appx", "bat", "cmd", "ps1", "psm1", "vbs", "vbe",
    "js", "jse", "wsf", "wsh", "hta", "cpl", "msc", "jar", "lnk", "url", "reg", "inf", "scf",
    "application", "gadget", "dll", "sh", "command", "app", "pkg", "desktop", "chm", "iso", "img",
];
/// Extensions que l'on ouvre sans méfiance.
const FAMILIAR: &[&str] = &[
    "pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "odt", "txt", "rtf", "csv", "jpg", "jpeg",
    "png", "gif", "mp3", "mp4", "avi", "mov", "zip", "html",
];
/// Sources de programmes : « .js » y est normal, inutile d'alerter.
const HARMLESS_CONTEXT: &[&str] = &["js", "sh", "url", "iso", "img", "reg", "inf", "dll", "jar"];

pub fn extension(path: &str) -> String {
    let name = path.rsplit(['/', '\\']).next().unwrap_or(path);
    name.rsplit_once('.').map(|(_, e)| e.trim().to_ascii_lowercase()).unwrap_or_default()
}

pub fn is_executable_name(path: &str) -> bool {
    EXECUTABLE.contains(&extension(path).as_str())
}

fn name_findings(entry: &Entry, findings: &mut Vec<Finding>) {
    let last = extension(&entry.path);
    if EXECUTABLE.contains(&last.as_str()) {
        let stem = &entry.path[..entry.path.len().saturating_sub(last.len() + 1)];
        let disguised = FAMILIAR.contains(&extension(stem.trim_end()).as_str())
            || stem.ends_with("   ");
        if disguised {
            findings.push(Finding::at(FindingCode::DeceptiveExtension, Severity::Danger, &entry.path));
        } else {
            let quiet = HARMLESS_CONTEXT.contains(&last.as_str());
            let severity = if quiet { Severity::Info } else { Severity::Warning };
            findings.push(Finding::at(FindingCode::Executable, severity, &entry.path).with(last));
        }
    }
    if entry.mode.is_some_and(|m| m & 0o6000 != 0) {
        findings.push(Finding::at(FindingCode::ElevatedRights, Severity::Warning, &entry.path));
    }
}
