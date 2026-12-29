//! Conversion d'un format à l'autre et modification d'une archive existante.
//!
//! Rien n'est modifié sur place : la nouvelle archive est écrite à côté, puis elle
//! remplace l'ancienne d'un seul geste. Une coupure de courant laisse l'originale intacte.

use crate::create::{self, ArchiveWriter, Meta, WriteOptions};
use crate::formats::{Flow, Sink};
use crate::inputs::{self, InputKind};
use crate::{Archive, Control, Entry, EntryKind, Error, Guard, Limits, Phase, Progress, Result, Source, motw, paths};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct EditPlan {
    /// Chemins à retirer. Un dossier emporte tout son contenu.
    pub remove: Vec<String>,
    pub rename: Vec<(String, String)>,
    pub add: Vec<PathBuf>,
    /// Dossier de l'archive qui reçoit les ajouts.
    pub add_into: String,
    /// Accepte de perdre ce qui ne peut pas être réécrit : liens physiques, chemins piégés…
    pub accept_losses: bool,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RewriteReport {
    pub files: u64,
    pub removed: u64,
    pub added: u64,
    pub skipped: Vec<String>,
    pub output_bytes: u64,
}

struct Rewrite<'a> {
    out: Box<dyn ArchiveWriter>,
    plan: &'a EditPlan,
    control: Control,
    total: u64,
    done: u64,
    report: RewriteReport,
}

fn covers(prefix: &str, path: &str) -> bool {
    let prefix = prefix.trim_end_matches('/');
    path.strip_prefix(prefix).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

impl EditPlan {
    fn removes(&self, path: &str) -> bool {
        self.remove.iter().any(|r| covers(r, path))
    }

    fn renamed(&self, path: &str) -> String {
        self.rename
            .iter()
            .find(|(from, _)| covers(from, path))
            .map_or_else(|| path.to_owned(), |(from, to)| {
                format!("{}{}", to.trim_end_matches('/'), &path[from.trim_end_matches('/').len()..])
            })
    }
}

impl Sink for Rewrite<'_> {
    fn entry(&mut self, entry: &Entry, data: &mut dyn Read) -> Result<Flow> {
        // Une archive réécrite ne doit pas transporter les pièges de l'ancienne.
        let clean = paths::clean(&entry.path, false);
        if self.plan.removes(&entry.path) {
            self.report.removed += 1;
            return Ok(Flow::Continue);
        }
        if clean.blocked().is_some() {
            self.report.skipped.push(entry.path.clone());
            return Ok(Flow::Continue);
        }
        let path = clean.display();
        if self.plan.removes(&path) {
            self.report.removed += 1;
            return Ok(Flow::Continue);
        }
        let meta = Meta {
            path: self.plan.renamed(&path),
            size: entry.size,
            modified: entry.modified,
            mode: entry.mode,
        };
        match entry.kind {
            EntryKind::Directory => self.out.directory(&meta)?,
            EntryKind::File => {
                self.out.file(&meta, data)?;
                self.report.files += 1;
                self.done = self.done.saturating_add(entry.size.unwrap_or(0));
                self.control.report(&Progress {
                    phase: Phase::Compressing,
                    current: path,
                    done_bytes: self.done,
                    total_bytes: self.total,
                    done_files: self.report.files,
                });
            }
            EntryKind::Symlink => match &entry.link_target {
                Some(target) if paths::link_stays_inside(&clean, target) => {
                    self.out.symlink(&meta, target)?;
                }
                _ => self.report.skipped.push(entry.path.clone()),
            },
            EntryKind::Hardlink | EntryKind::Special => self.report.skipped.push(entry.path.clone()),
        }
        Ok(Flow::Continue)
    }
}

fn rewrite(
    archive: &Archive,
    password: Option<&str>,
    destination: &Path,
    options: &WriteOptions,
    plan: &EditPlan,
    limits: &Limits,
    control: &Control,
) -> Result<(tempfile::NamedTempFile, RewriteReport)> {
    let len = archive.source().len();
    let entries = archive.list(password, &Guard::new(limits.clone(), control.clone(), len))?;
    let guard = Guard::new(limits.clone(), control.clone(), len);
    let temp = inputs::temp_beside(destination)?;
    let out = create::writer(Box::new(io::BufWriter::new(temp.reopen()?)), options)?;
    let mut job = Rewrite {
        out,
        plan,
        control: control.clone(),
        total: entries.iter().filter_map(|e| e.size).fold(0, u64::saturating_add),
        done: 0,
        report: RewriteReport::default(),
    };
    archive.read(password, &guard, &|_| true, &mut job)?;
    let Rewrite { mut out, mut report, .. } = job;
    report.added = add_files(out.as_mut(), plan, control)?;
    out.finish()?;
    report.output_bytes = fs::metadata(temp.path())?.len();
    Ok((temp, report))
}

fn add_files(out: &mut dyn ArchiveWriter, plan: &EditPlan, control: &Control) -> Result<u64> {
    let prefix = paths::clean(&plan.add_into, false);
    if !plan.add_into.trim_matches('/').is_empty() && prefix.blocked().is_some() {
        return Err(Error::UnsafePath(plan.add_into.clone()));
    }
    let mut added = 0;
    for input in inputs::collect(&plan.add, &[])? {
        control.check()?;
        let mut meta = input.meta;
        if !prefix.components.is_empty() {
            meta.path = format!("{}/{}", prefix.display(), meta.path);
        }
        match input.kind {
            InputKind::Directory => out.directory(&meta)?,
            InputKind::Symlink(target) => out.symlink(&meta, &target)?,
            InputKind::File => {
                out.file(&meta, &mut fs::File::open(&input.disk_path)?)?;
                added += 1;
            }
        }
    }
    Ok(added)
}

/// Une archive dont même les noms étaient cachés ne doit pas les montrer après coup.
fn keep_names_hidden(archive: &Archive, options: &WriteOptions, limits: &Limits, control: &Control) -> WriteOptions {
    let guard = Guard::new(limits.clone(), control.clone(), archive.source().len());
    let hidden = options.password.is_some()
        && archive.can_encrypt_names()
        && matches!(archive.list(None, &guard), Err(Error::PasswordRequired | Error::BadPassword));
    WriteOptions { encrypt_names: options.encrypt_names || hidden, ..options.clone() }
}

/// Convertit une archive sans jamais poser ses fichiers sur le disque.
pub fn convert(
    archive: &Archive,
    password: Option<&str>,
    destination: &Path,
    options: &WriteOptions,
    limits: &Limits,
    control: &Control,
) -> Result<RewriteReport> {
    if destination.exists() {
        return Err(Error::AlreadyExists(destination.display().to_string()));
    }
    let plan = EditPlan::default();
    let options = keep_names_hidden(archive, options, limits, control);
    let (temp, report) = rewrite(archive, password, destination, &options, &plan, limits, control)?;
    inputs::persist(temp, destination, false)?;
    if let Some(origin) = archive.source().path() {
        motw::copy(origin, destination);
    }
    Ok(report)
}

/// Ajoute, retire ou renomme dans une archive existante.
pub fn edit(
    path: &Path,
    options: &WriteOptions,
    plan: &EditPlan,
    limits: &Limits,
    control: &Control,
) -> Result<RewriteReport> {
    let source = Source::from_path(path)?;
    if source.path() != Some(path) || source.len() != fs::metadata(path)?.len() {
        return Err(Error::UnsupportedFeature("modifier une archive en plusieurs volumes".into()));
    }
    let archive = Archive::open(source)?;
    let options = WriteOptions { format: archive.format(), ..options.clone() };
    let options = keep_names_hidden(&archive, &options, limits, control);
    let password = options.password.as_deref();
    let (temp, report) = rewrite(&archive, password, path, &options, plan, limits, control)?;
    if let Some(first) = report.skipped.first().filter(|_| !plan.accept_losses) {
        return Err(Error::WouldLose { count: report.skipped.len(), first: first.clone() });
    }
    let mark = motw::read(path);
    inputs::persist(temp, path, true)?;
    if let Some(mark) = mark {
        let _ = motw::write(path, &mark);
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_dossier_emporte_son_contenu_mais_pas_ses_voisins() {
        assert!(covers("photos", "photos/a.jpg"));
        assert!(covers("photos/", "photos"));
        assert!(!covers("photos", "photos2/a.jpg"));
    }

    #[test]
    fn renommage_de_dossier() {
        let plan = EditPlan { rename: vec![("a".into(), "b/c".into())], ..EditPlan::default() };
        assert_eq!(plan.renamed("a/x.txt"), "b/c/x.txt");
        assert_eq!(plan.renamed("ab.txt"), "ab.txt");
    }
}
