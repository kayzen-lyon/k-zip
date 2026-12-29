//! Du disque vers une archive : inventaire des fichiers, compression, vérification.

use crate::create::{self, Meta, WriteOptions};
use crate::{Archive, Container, Control, Error, Guard, Limits, Phase, Progress, Result, Source, split};
use globset::{Glob, GlobSet, GlobSetBuilder};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;
use walkdir::WalkDir;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputKind {
    File,
    Directory,
    Symlink(String),
}

#[derive(Debug, Clone)]
pub struct Input {
    pub disk_path: PathBuf,
    pub kind: InputKind,
    pub meta: Meta,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CreateOptions {
    pub write: WriteOptions,
    /// Motifs à écarter : `*.tmp`, `node_modules`…
    pub exclude: Vec<String>,
    /// Taille d'un volume, en octets.
    pub volume_bytes: Option<u64>,
    /// Relit l'archive et contrôle chaque somme avant de la publier.
    pub verify: bool,
    pub overwrite: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateReport {
    pub outputs: Vec<PathBuf>,
    pub files: u64,
    pub input_bytes: u64,
    pub output_bytes: u64,
    pub verified: bool,
}

fn exclusions(patterns: &[String]) -> Result<GlobSet> {
    let mut set = GlobSetBuilder::new();
    for pattern in patterns.iter().map(|p| p.trim()).filter(|p| !p.is_empty()) {
        let glob = Glob::new(pattern).map_err(|e| Error::Invalid(format!("motif « {pattern} » : {e}")))?;
        set.add(glob);
    }
    set.build().map_err(|e| Error::Invalid(e.to_string()))
}

/// Dresse la liste de ce qui entrera dans l'archive. Les liens ne sont jamais suivis.
pub fn collect(paths: &[PathBuf], exclude: &[String]) -> Result<Vec<Input>> {
    let excluded = exclusions(exclude)?;
    let mut inputs = Vec::new();
    for root in paths {
        let root = if root.file_name().is_none() { fs::canonicalize(root)? } else { root.clone() };
        let base = root.parent().map(Path::to_path_buf).unwrap_or_default();
        let hidden = |path: &Path| {
            let relative = path.strip_prefix(&base).unwrap_or(path);
            excluded.is_match(relative) || path.file_name().is_some_and(|n| excluded.is_match(n))
        };
        for item in WalkDir::new(&root).sort_by_file_name().into_iter().filter_entry(|e| !hidden(e.path())) {
            let item = item.map_err(|e| Error::Io(e.into()))?;
            if let Some(input) = describe(item.path(), &base)? {
                inputs.push(input);
            }
        }
    }
    Ok(inputs)
}

fn describe(path: &Path, base: &Path) -> Result<Option<Input>> {
    let disk = fs::symlink_metadata(path)?;
    let relative = path.strip_prefix(base).unwrap_or(path);
    let name = relative.to_string_lossy().replace('\\', "/");
    if name.is_empty() {
        return Ok(None);
    }
    let kind = if disk.file_type().is_symlink() {
        InputKind::Symlink(fs::read_link(path)?.to_string_lossy().replace('\\', "/"))
    } else if disk.is_dir() {
        InputKind::Directory
    } else if disk.is_file() {
        InputKind::File
    } else {
        return Ok(None);
    };
    let modified = disk
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .and_then(|d| i64::try_from(d.as_secs()).ok());
    let meta = Meta {
        path: name,
        size: (kind == InputKind::File).then_some(disk.len()),
        modified,
        mode: unix_mode(&disk),
    };
    Ok(Some(Input { disk_path: path.to_path_buf(), kind, meta }))
}

#[cfg(unix)]
fn unix_mode(meta: &fs::Metadata) -> Option<u32> {
    use std::os::unix::fs::PermissionsExt;
    Some(meta.permissions().mode())
}

#[cfg(not(unix))]
fn unix_mode(_: &fs::Metadata) -> Option<u32> {
    None
}

/// Lecteur qui signale la progression et obéit à l'annulation.
struct Tracked<'a, R> {
    inner: R,
    control: &'a Control,
    progress: &'a mut Progress,
}

impl<R: Read> Read for Tracked<'_, R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.control.check()?;
        let n = self.inner.read(buf)?;
        self.progress.done_bytes += n as u64;
        self.control.report(self.progress);
        Ok(n)
    }
}

pub fn create(
    paths: &[PathBuf],
    destination: &Path,
    options: &CreateOptions,
    control: &Control,
) -> Result<CreateReport> {
    let mut inputs = collect(paths, &options.exclude)?;
    // L'archive en cours d'écriture ne doit pas s'avaler elle-même.
    inputs.retain(|i| i.disk_path != destination);
    if !inputs.iter().any(|i| i.kind != InputKind::Directory) && inputs.is_empty() {
        return Err(Error::Invalid("aucun fichier à compresser".into()));
    }
    if options.write.format.container == Container::SevenZ {
        // Des fichiers de même type côte à côte se compressent mieux.
        inputs.sort_by_cached_key(|i| {
            (i.kind != InputKind::Directory, i.disk_path.extension().map(|e| e.to_ascii_lowercase()))
        });
    }
    write_inputs(&inputs, destination, options, control)
}

fn check_destination(destination: &Path, options: &CreateOptions) -> Result<()> {
    let first_volume = split::volume_path(destination, 1);
    let taken = if options.volume_bytes.is_some() { first_volume.exists() } else { destination.exists() };
    if taken && !options.overwrite {
        return Err(Error::AlreadyExists(destination.display().to_string()));
    }
    Ok(())
}

fn write_inputs(
    inputs: &[Input],
    destination: &Path,
    options: &CreateOptions,
    control: &Control,
) -> Result<CreateReport> {
    options.write.validate()?;
    check_destination(destination, options)?;
    let temp = temp_beside(destination)?;
    let mut progress = Progress {
        phase: Phase::Compressing,
        current: String::new(),
        done_bytes: 0,
        total_bytes: inputs.iter().filter_map(|i| i.meta.size).sum(),
        done_files: 0,
    };
    let mut writer = create::writer(Box::new(io::BufWriter::new(temp.reopen()?)), &options.write)?;
    for input in inputs {
        control.check()?;
        progress.current.clone_from(&input.meta.path);
        match &input.kind {
            InputKind::Directory => writer.directory(&input.meta)?,
            InputKind::Symlink(target) => writer.symlink(&input.meta, target)?,
            InputKind::File => {
                let inner = fs::File::open(&input.disk_path)?;
                writer.file(&input.meta, &mut Tracked { inner, control, progress: &mut progress })?;
                progress.done_files += 1;
            }
        }
    }
    writer.finish()?;
    if options.verify {
        verify(temp.path(), progress.done_files, options, control)?;
    }
    let output_bytes = fs::metadata(temp.path())?.len();
    let outputs = publish(temp, destination, options, control)?;
    Ok(CreateReport {
        outputs,
        files: progress.done_files,
        input_bytes: progress.done_bytes,
        output_bytes,
        verified: options.verify,
    })
}

pub(crate) fn temp_beside(destination: &Path) -> Result<tempfile::NamedTempFile> {
    let folder = destination.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    fs::create_dir_all(folder)?;
    // Le nom final reste en suffixe : Brotli ne se reconnaît qu'à son extension.
    let name = destination.file_name().unwrap_or_default().to_string_lossy();
    Ok(tempfile::Builder::new().prefix(".kzip-").suffix(&format!(".{name}")).tempfile_in(folder)?)
}

fn verify(path: &Path, files: u64, options: &CreateOptions, control: &Control) -> Result<()> {
    let source = Source::from_path(path)?;
    // Nos propres données peuvent être très compressibles : pas de contrôle de rapport.
    let limits = Limits { max_ratio: u64::MAX, max_total_bytes: u64::MAX, max_entry_bytes: u64::MAX, ..Limits::default() };
    let guard = Guard::new(limits, control.clone(), source.len());
    let report = Archive::open(source)?.test(options.write.password.as_deref(), &guard)?;
    match report.failures.first() {
        Some(failure) => Err(Error::Corrupt(format!("vérification : {}", failure.path))),
        None if report.files < files => Err(Error::Corrupt("vérification : fichier manquant".into())),
        None => Ok(()),
    }
}

fn publish(
    temp: tempfile::NamedTempFile,
    destination: &Path,
    options: &CreateOptions,
    control: &Control,
) -> Result<Vec<PathBuf>> {
    let size = fs::metadata(temp.path())?.len();
    match options.volume_bytes.filter(|v| size > *v) {
        Some(volume) => split::split_as(temp.path(), destination, volume, options.overwrite, control),
        None => {
            persist(temp, destination, options.overwrite)?;
            Ok(vec![destination.to_path_buf()])
        }
    }
}

pub(crate) fn persist(temp: tempfile::NamedTempFile, destination: &Path, overwrite: bool) -> Result<()> {
    make_readable(temp.path());
    if overwrite {
        temp.persist(destination).map_err(|e| e.error)?;
    } else {
        temp.persist_noclobber(destination).map_err(|e| e.error)?;
    }
    Ok(())
}

/// Un fichier temporaire naît privé (0600) ; l'archive finale suit l'usage courant.
fn make_readable(_path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(_path, fs::Permissions::from_mode(0o644));
    }
}
