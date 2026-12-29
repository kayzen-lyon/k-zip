//! Extraction sûre : la seule porte de K. Zip vers le disque.

use crate::archive::Failure;
use crate::formats::{Flow, Sink};
use crate::paths::{self, CleanPath, PathIssue};
use crate::{Archive, Control, Entry, EntryKind, Error, Guard, LimitKind, Limits, Phase, Progress, Result, motw};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Overwrite {
    /// Garde les deux : « rapport (2).pdf ».
    #[default]
    Rename,
    Skip,
    Replace,
    /// S'arrête au premier fichier déjà présent.
    Fail,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Links {
    #[default]
    Block,
    /// Crée les liens qui restent dans le dossier, en tout dernier.
    KeepInside,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Layout {
    /// Un sous-dossier au nom de l'archive, sauf si elle n'a qu'une racine.
    #[default]
    Smart,
    Flat,
    Subfolder,
}

/// Décision d'un contrôle de contenu, prise avant que le fichier n'apparaisse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContentVerdict {
    Accept,
    /// Écrit, mais sans avoir pu être contrôlé : le rapport le compte.
    Unchecked,
    Reject(String),
}

/// Branchement des moteurs de sécurité. Le fichier est encore sous un nom temporaire.
pub trait ContentInspector: Send + Sync {
    fn inspect(&self, entry: &Entry, file: &Path) -> ContentVerdict;
}

pub struct ExtractOptions<'a> {
    pub destination: PathBuf,
    pub password: Option<String>,
    pub limits: Limits,
    pub overwrite: Overwrite,
    pub links: Links,
    pub layout: Layout,
    /// Indices à extraire. `None` : tout.
    pub selection: Option<HashSet<usize>>,
    pub propagate_mark: bool,
    pub inspector: Option<&'a dyn ContentInspector>,
}

impl ExtractOptions<'_> {
    pub fn to(destination: impl Into<PathBuf>) -> Self {
        Self {
            destination: destination.into(),
            password: None,
            limits: Limits::default(),
            overwrite: Overwrite::default(),
            links: Links::default(),
            layout: Layout::default(),
            selection: None,
            propagate_mark: true,
            inspector: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Skipped {
    pub path: String,
    pub reason: SkipReason,
    pub detail: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SkipReason {
    UnsafePath,
    LinkBlocked,
    LinkEscapes,
    SpecialFile,
    AlreadyExists,
    RejectedByScanner,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Renamed {
    pub from: String,
    pub to: String,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtractReport {
    pub destination: PathBuf,
    pub files: u64,
    pub directories: u64,
    pub links: u64,
    pub bytes: u64,
    pub skipped: Vec<Skipped>,
    pub renamed: Vec<Renamed>,
    pub failures: Vec<Failure>,
    /// Fichiers écrits sans que l'antivirus demandé ait pu les contrôler.
    pub not_scanned: u64,
}

impl ExtractReport {
    pub fn is_clean(&self) -> bool {
        self.skipped.is_empty() && self.failures.is_empty()
    }
}

pub fn extract(archive: &Archive, options: &ExtractOptions, control: Control) -> Result<ExtractReport> {
    let password = options.password.as_deref();
    let len = archive.source().len();
    // Deux compteurs : lister un TAR.GZ relit tout le flux, ce ne doit pas compter double.
    let entries = archive.list(password, &Guard::new(options.limits.clone(), control.clone(), len))?;
    let wanted = |e: &Entry| options.selection.as_ref().is_none_or(|s| s.contains(&e.index));
    let total: u64 = entries.iter().filter(|e| wanted(e)).filter_map(|e| e.size).fold(0, u64::saturating_add);

    fs::create_dir_all(&options.destination)?;
    ensure_space(&options.destination, total, &options.limits)?;
    let root = root_folder(archive, &entries, options)?;
    let guard = Guard::new(options.limits.clone(), control, len);
    let mark = archive.source().path().filter(|_| options.propagate_mark).and_then(motw::read);

    let mut job = Job {
        options,
        guard: &guard,
        root: root.clone(),
        mark,
        total,
        ready: HashSet::new(),
        published: HashMap::new(),
        created_files: Vec::new(),
        created_dirs: Vec::new(),
        links: Vec::new(),
        report: ExtractReport { destination: root, ..ExtractReport::default() },
    };
    let outcome = job
        .prepare_root()
        .and_then(|()| archive.read(password, &guard, &wanted, &mut job))
        .and_then(|()| job.create_links());
    match outcome {
        Ok(()) => Ok(job.report),
        Err(error) => {
            job.roll_back();
            Err(guard.explain(error))
        }
    }
}

fn ensure_space(destination: &Path, needed: u64, limits: &Limits) -> Result<()> {
    let needed = needed.min(limits.max_total_bytes);
    match fs4::available_space(destination) {
        Ok(free) if free < needed => Err(Error::Limit { kind: LimitKind::DiskSpace, max: free }),
        _ => Ok(()),
    }
}

fn root_folder(archive: &Archive, entries: &[Entry], options: &ExtractOptions) -> Result<PathBuf> {
    let subfolder = match options.layout {
        Layout::Flat => false,
        Layout::Subfolder => true,
        Layout::Smart => {
            let mut roots = HashSet::new();
            for entry in entries {
                let clean = paths::clean(&entry.path, cfg!(windows));
                let single_file = clean.components.len() == 1 && !entry.is_dir();
                if let Some(first) = clean.components.into_iter().next() {
                    roots.insert((first, single_file));
                }
            }
            roots.len() > 1
        }
    };
    if !subfolder {
        return Ok(options.destination.clone());
    }
    let name = paths::clean(&archive.source().stem(), true);
    let name = name.components.last().cloned().unwrap_or_else(|| "archive".into());
    let wanted = options.destination.join(name);
    Ok(if options.overwrite == Overwrite::Rename && fs::symlink_metadata(&wanted).is_ok() {
        free_name(&wanted)
    } else {
        wanted
    })
}

/// Premier nom libre : « a.txt », « a (2).txt », « a (3).txt »…
pub(crate) fn free_name(path: &Path) -> PathBuf {
    if fs::symlink_metadata(path).is_err() {
        return path.to_path_buf();
    }
    let stem = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let extension = path.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    (2..)
        .map(|n| path.with_file_name(format!("{stem} ({n}){extension}")))
        .find(|p| fs::symlink_metadata(p).is_err())
        .unwrap_or_else(|| path.to_path_buf())
}

struct Job<'a> {
    options: &'a ExtractOptions<'a>,
    guard: &'a Guard,
    root: PathBuf,
    mark: Option<Vec<u8>>,
    total: u64,
    /// Dossiers dont on a vérifié qu'ils ne sont pas des liens.
    ready: HashSet<PathBuf>,
    /// Clé de collision vers chemin réellement écrit.
    published: HashMap<String, PathBuf>,
    created_files: Vec<PathBuf>,
    created_dirs: Vec<PathBuf>,
    links: Vec<(CleanPath, Entry)>,
    report: ExtractReport,
}

/// Lien symbolique, jonction ou tout autre point d'analyse NTFS.
fn is_link(meta: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const REPARSE_POINT: u32 = 0x400;
        meta.file_attributes() & REPARSE_POINT != 0
    }
    #[cfg(not(windows))]
    {
        meta.file_type().is_symlink()
    }
}

impl Job<'_> {
    fn prepare_root(&mut self) -> Result<()> {
        if fs::symlink_metadata(&self.root).is_err() {
            fs::create_dir(&self.root)?;
            self.created_dirs.push(self.root.clone());
        }
        // Le dossier choisi par l'utilisateur peut être un lien : c'est son choix.
        // Un sous-dossier que nous avons déduit de l'archive, non.
        if self.root != self.options.destination && is_link(&fs::symlink_metadata(&self.root)?) {
            return Err(Error::UnsafePath(self.root.display().to_string()));
        }
        self.ready.insert(self.root.clone());
        Ok(())
    }

    /// Crée un dossier étape par étape, en refusant de traverser un lien.
    fn ensure_dir(&mut self, components: &[String]) -> Result<PathBuf> {
        let mut path = self.root.clone();
        for component in components {
            path.push(component);
            if self.ready.contains(&path) {
                continue;
            }
            match fs::symlink_metadata(&path) {
                Ok(meta) if is_link(&meta) || !meta.is_dir() => {
                    return Err(Error::UnsafePath(path.display().to_string()));
                }
                Ok(_) => {}
                Err(_) => {
                    fs::create_dir(&path)?;
                    self.created_dirs.push(path.clone());
                }
            }
            self.ready.insert(path.clone());
        }
        Ok(path)
    }

    fn skip(&mut self, entry: &Entry, reason: SkipReason, detail: Option<String>) -> Result<Flow> {
        self.report.skipped.push(Skipped { path: entry.path.clone(), reason, detail });
        Ok(Flow::Continue)
    }

    /// Choisit où écrire, ou `None` si le fichier doit être laissé de côté.
    fn target(&self, clean: &CleanPath, parent: &Path) -> Result<Option<PathBuf>> {
        let name = clean.components.last().map(String::as_str).unwrap_or_default();
        let path = parent.join(name);
        // Un doublon à l'intérieur de l'archive n'écrase jamais le premier.
        if self.published.contains_key(&clean.collision_key()) {
            return Ok(Some(free_name(&path)));
        }
        let Ok(meta) = fs::symlink_metadata(&path) else { return Ok(Some(path)) };
        match self.options.overwrite {
            Overwrite::Rename => Ok(Some(free_name(&path))),
            Overwrite::Skip => Ok(None),
            Overwrite::Fail => Err(Error::AlreadyExists(path.display().to_string())),
            Overwrite::Replace if meta.is_dir() || is_link(&meta) => {
                Err(Error::UnsafePath(path.display().to_string()))
            }
            Overwrite::Replace => Ok(Some(path)),
        }
    }

    fn write_file(&mut self, entry: &Entry, clean: &CleanPath, data: &mut dyn Read) -> Result<Flow> {
        let folders = &clean.components[..clean.components.len() - 1];
        let parent = self.ensure_dir(folders)?;
        let Some(target) = self.target(clean, &parent)? else {
            return self.skip(entry, SkipReason::AlreadyExists, None);
        };
        // Écriture sous un nom temporaire : un fichier incomplet n'est jamais visible.
        let mut temp = tempfile::Builder::new().prefix(".kzip-").suffix(".part").tempfile_in(&parent)?;
        let bytes = self.copy(entry, data, temp.as_file_mut())?;
        let verdict = self.options.inspector.map_or(ContentVerdict::Accept, |i| i.inspect(entry, temp.path()));
        if let ContentVerdict::Reject(reason) = verdict {
            return self.skip(entry, SkipReason::RejectedByScanner, Some(reason));
        }
        apply_metadata(temp.as_file(), entry);
        let existed = fs::symlink_metadata(&target).is_ok();
        if self.options.overwrite == Overwrite::Replace {
            temp.persist(&target).map_err(|e| e.error)?;
        } else {
            temp.persist_noclobber(&target).map_err(|e| e.error)?;
        }
        if !existed {
            self.created_files.push(target.clone());
        }
        if let Some(mark) = &self.mark {
            // Un disque FAT ne connaît pas ces étiquettes : ce n'est pas une erreur.
            let _ = motw::write(&target, mark);
        }
        self.publish(entry, clean, target);
        self.report.files += 1;
        self.report.bytes += bytes;
        self.report.not_scanned += u64::from(verdict == ContentVerdict::Unchecked);
        Ok(Flow::Continue)
    }

    fn publish(&mut self, entry: &Entry, clean: &CleanPath, target: PathBuf) {
        let written = target.strip_prefix(&self.root).unwrap_or(&target);
        let to = written.to_string_lossy().replace('\\', "/");
        let from = entry.path.replace('\\', "/");
        if to != from.trim_start_matches("./") {
            self.report.renamed.push(Renamed { from: entry.path.clone(), to });
        }
        self.published.entry(clean.collision_key()).or_insert(target);
    }

    fn copy(&self, entry: &Entry, data: &mut dyn Read, out: &mut fs::File) -> Result<u64> {
        let mut buffer = vec![0_u8; 256 * 1024];
        let mut written = 0;
        loop {
            let n = match data.read(&mut buffer) {
                Ok(0) => break,
                Ok(n) => n,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(e.into()),
            };
            written += n as u64;
            // Seconde barrière : même un adaptateur qui oublierait de compter s'arrête ici.
            self.guard.check()?;
            let limits = self.guard.limits();
            if written > limits.max_entry_bytes {
                return Err(self.guard.trip(LimitKind::FileSize, limits.max_entry_bytes));
            }
            if self.report.bytes + written > limits.max_total_bytes {
                return Err(self.guard.trip(LimitKind::TotalSize, limits.max_total_bytes));
            }
            out.write_all(&buffer[..n])?;
            self.guard.control().report(&Progress {
                phase: Phase::Extracting,
                current: entry.path.clone(),
                done_bytes: self.report.bytes + written,
                total_bytes: self.total,
                done_files: self.report.files,
            });
        }
        out.flush()?;
        Ok(written)
    }

    fn handle(&mut self, entry: &Entry, data: &mut dyn Read) -> Result<Flow> {
        let clean = paths::clean(&entry.path, cfg!(windows));
        if clean.issues == [PathIssue::Empty] && entry.is_dir() {
            return Ok(Flow::Continue);
        }
        if clean.blocked().is_some() {
            return self.skip(entry, SkipReason::UnsafePath, None);
        }
        match entry.kind {
            EntryKind::File => self.write_file(entry, &clean, data),
            EntryKind::Directory => {
                self.ensure_dir(&clean.components)?;
                self.report.directories += 1;
                Ok(Flow::Continue)
            }
            EntryKind::Special => self.skip(entry, SkipReason::SpecialFile, None),
            EntryKind::Symlink | EntryKind::Hardlink => {
                self.links.push((clean, entry.clone()));
                Ok(Flow::Continue)
            }
        }
    }

    /// Les liens viennent en dernier : aucun fichier ne peut donc passer au travers.
    fn create_links(&mut self) -> Result<()> {
        for (clean, entry) in std::mem::take(&mut self.links) {
            self.guard.check()?;
            let result = match entry.kind {
                EntryKind::Hardlink => self.copy_hardlink(&clean, &entry),
                _ => self.create_symlink(&clean, &entry),
            };
            if let Err(error) = result {
                self.failed(&entry, error)?;
            }
        }
        Ok(())
    }

    /// Un lien physique devient une copie d'un fichier que nous venons d'extraire.
    fn copy_hardlink(&mut self, clean: &CleanPath, entry: &Entry) -> Result<()> {
        let target = paths::clean(entry.link_target.as_deref().unwrap_or(""), cfg!(windows));
        let Some(source) = self.published.get(&target.collision_key()).cloned() else {
            self.skip(entry, SkipReason::LinkEscapes, entry.link_target.clone())?;
            return Ok(());
        };
        let mut data = self.guard.wrap(fs::File::open(source)?);
        self.write_file(entry, clean, &mut data)?;
        Ok(())
    }

    fn create_symlink(&mut self, clean: &CleanPath, entry: &Entry) -> Result<()> {
        let target = entry.link_target.clone().unwrap_or_default();
        if self.options.links == Links::Block {
            self.skip(entry, SkipReason::LinkBlocked, Some(target))?;
            return Ok(());
        }
        if !paths::link_stays_inside(clean, &target) || !self.route_is_plain(clean, &target) {
            self.skip(entry, SkipReason::LinkEscapes, Some(target))?;
            return Ok(());
        }
        let parent = self.ensure_dir(&clean.components[..clean.components.len() - 1])?;
        let path = parent.join(clean.components.last().map(String::as_str).unwrap_or_default());
        if fs::symlink_metadata(&path).is_ok() {
            self.skip(entry, SkipReason::AlreadyExists, None)?;
            return Ok(());
        }
        make_symlink(&target, &path, parent.join(&target).is_dir())?;
        self.created_files.push(path);
        self.report.links += 1;
        Ok(())
    }

    /// Refuse une cible dont le trajet passe par un autre lien : sinon deux liens
    /// anodins mis bout à bout pourraient sortir du dossier.
    fn route_is_plain(&self, link: &CleanPath, target: &str) -> bool {
        let mut path = self.root.clone();
        path.extend(&link.components[..link.components.len() - 1]);
        for part in target.split(['/', '\\']).filter(|p| !matches!(*p, "" | ".")) {
            if part == ".." {
                path.pop();
            } else {
                path.push(part);
            }
            if fs::symlink_metadata(&path).is_ok_and(|m| is_link(&m)) {
                return false;
            }
        }
        true
    }

    /// Efface ce que cette extraction a créé, et seulement cela.
    fn roll_back(&self) {
        for file in self.created_files.iter().rev() {
            let _ = fs::remove_file(file);
        }
        // `remove_dir` échoue sur un dossier non vide : rien d'étranger ne disparaît.
        for dir in self.created_dirs.iter().rev() {
            let _ = fs::remove_dir(dir);
        }
    }
}

impl Sink for Job<'_> {
    fn entry(&mut self, entry: &Entry, data: &mut dyn Read) -> Result<Flow> {
        match self.handle(entry, data) {
            Ok(flow) => Ok(flow),
            Err(error) => self.failed(entry, error),
        }
    }

    fn failed(&mut self, entry: &Entry, error: Error) -> Result<Flow> {
        let error = self.guard.explain(error);
        let disk_full = matches!(&error, Error::Io(e) if e.kind() == io::ErrorKind::StorageFull);
        if error.is_fatal() || disk_full || matches!(error, Error::AlreadyExists(_)) {
            return Err(error);
        }
        self.report.failures.push(Failure::new(&entry.path, &error));
        Ok(Flow::Continue)
    }
}

fn apply_metadata(file: &fs::File, entry: &Entry) {
    if let Some(seconds) = entry.modified.and_then(|s| u64::try_from(s).ok())
        && let Some(time) = SystemTime::UNIX_EPOCH.checked_add(Duration::from_secs(seconds))
    {
        let _ = file.set_modified(time);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        // Ni setuid, ni setgid, ni écriture pour les autres.
        let mode = entry.mode.map_or(0o644, |m| (m & 0o755) | 0o600);
        let _ = file.set_permissions(fs::Permissions::from_mode(mode));
    }
}

#[cfg(unix)]
fn make_symlink(target: &str, link: &Path, _is_dir: bool) -> Result<()> {
    Ok(std::os::unix::fs::symlink(target, link)?)
}

#[cfg(windows)]
fn make_symlink(target: &str, link: &Path, is_dir: bool) -> Result<()> {
    use std::os::windows::fs::{symlink_dir, symlink_file};
    let target = target.replace('/', "\\");
    let made = if is_dir { symlink_dir(target, link) } else { symlink_file(target, link) };
    Ok(made?)
}
