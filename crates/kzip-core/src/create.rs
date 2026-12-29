//! Création d'archives. Un seul trait, `ArchiveWriter`, pour tous les formats écrits.

use crate::codec::{self, Encoder};
use crate::{Codec, Container, Error, Format, Result, time};
use serde::{Deserialize, Serialize};
use std::io::{self, Cursor, Read, Seek, Write};
use std::sync::{Arc, Mutex};

mod sevenz;
mod tar;
mod zip;

pub trait Output: Write + Seek + Send {}
impl<T: Write + Seek + Send> Output for T {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ZipMethod {
    /// Lisible partout, y compris par Windows et macOS sans rien installer.
    #[default]
    Deflate,
    Zstd,
    Bzip2,
    Xz,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct WriteOptions {
    pub format: Format,
    /// De 0 (sans compression) à 9 (le plus petit).
    pub level: u8,
    #[serde(skip_serializing)]
    pub password: Option<String>,
    /// Chiffre aussi les noms de fichiers. Format 7z seulement.
    pub encrypt_names: bool,
    pub zip_method: ZipMethod,
    /// Zéro : autant que de cœurs.
    pub threads: u32,
}

impl Default for WriteOptions {
    fn default() -> Self {
        Self {
            format: Format::plain(Container::Zip),
            level: 6,
            password: None,
            encrypt_names: false,
            zip_method: ZipMethod::default(),
            threads: 0,
        }
    }
}

impl WriteOptions {
    pub fn validate(&self) -> Result<()> {
        let encryptable = matches!(self.format.container, Container::Zip | Container::SevenZ);
        if self.password.is_some() && !encryptable {
            return Err(Error::UnsupportedFeature(format!(
                "le format {} ne sait pas chiffrer ; choisissez ZIP ou 7Z",
                self.format.label()
            )));
        }
        if self.password.as_deref() == Some("") {
            return Err(Error::Invalid("le mot de passe est vide".into()));
        }
        if self.encrypt_names && self.format.container != Container::SevenZ {
            return Err(Error::UnsupportedFeature(
                "seul le format 7Z sait cacher les noms de fichiers".into(),
            ));
        }
        if self.encrypt_names && self.password.is_none() {
            return Err(Error::Invalid("cacher les noms demande un mot de passe".into()));
        }
        Ok(())
    }

    pub(crate) fn worker_count(&self) -> u32 {
        if self.threads > 0 {
            return self.threads.min(256);
        }
        std::thread::available_parallelism().map_or(1, |n| u32::try_from(n.get()).unwrap_or(1))
    }
}

/// Devine le format voulu d'après le nom du fichier à créer.
pub fn format_from_name(name: &str) -> Option<Format> {
    let lower = name.to_lowercase();
    let tar = |c| Some(Format::coded(Container::Tar, c));
    let raw = |c| Some(Format::coded(Container::Raw, c));
    for (suffix, codec) in [
        (".tar.gz", Codec::Gz), (".tgz", Codec::Gz), (".tar.bz2", Codec::Bz2), (".tbz2", Codec::Bz2),
        (".tar.xz", Codec::Xz), (".txz", Codec::Xz), (".tar.zst", Codec::Zst), (".tzst", Codec::Zst),
        (".tar.lz4", Codec::Lz4), (".tar.br", Codec::Br), (".tbr", Codec::Br),
    ] {
        if lower.ends_with(suffix) {
            return tar(codec);
        }
    }
    match lower.rsplit_once('.')?.1 {
        "zip" | "zipx" | "cbz" => Some(Format::plain(Container::Zip)),
        "7z" | "cb7" => Some(Format::plain(Container::SevenZ)),
        "tar" => Some(Format::plain(Container::Tar)),
        "gz" => raw(Codec::Gz),
        "bz2" => raw(Codec::Bz2),
        "xz" => raw(Codec::Xz),
        "zst" => raw(Codec::Zst),
        "lz4" => raw(Codec::Lz4),
        "br" => raw(Codec::Br),
        _ => None,
    }
}

/// Description d'une entrée à écrire. `path` utilise toujours `/`.
#[derive(Debug, Clone, Default)]
pub struct Meta {
    pub path: String,
    pub size: Option<u64>,
    pub modified: Option<i64>,
    pub mode: Option<u32>,
}

pub trait ArchiveWriter {
    fn directory(&mut self, meta: &Meta) -> Result<()>;
    fn file(&mut self, meta: &Meta, data: &mut dyn Read) -> Result<()>;
    fn symlink(&mut self, meta: &Meta, target: &str) -> Result<()>;
    fn finish(self: Box<Self>) -> Result<()>;
}

pub fn writer(output: Box<dyn Output>, options: &WriteOptions) -> Result<Box<dyn ArchiveWriter>> {
    options.validate()?;
    let threads = options.worker_count();
    Ok(match options.format {
        Format { container: Container::Zip, codec: None } => {
            Box::new(self::zip::ZipOut::new(output, options.clone()))
        }
        Format { container: Container::SevenZ, codec: None } => {
            Box::new(self::sevenz::SevenZOut::new(output, options)?)
        }
        Format { container: Container::Tar, codec: Some(codec) } => {
            let encoder = codec::encoder(codec, Box::new(output), options.level, threads)?;
            Box::new(self::tar::TarOut::new(encoder))
        }
        Format { container: Container::Tar, codec: None } => {
            Box::new(self::tar::TarOut::new(Box::new(Plain(output))))
        }
        Format { container: Container::Raw, codec: Some(codec) } => Box::new(RawOut {
            encoder: codec::encoder(codec, Box::new(output), options.level, threads)?,
            used: false,
        }),
        other => {
            return Err(Error::UnsupportedFeature(format!("création d'archives {}", other.label())));
        }
    })
}

/// TAR sans compression.
struct Plain(Box<dyn Output>);

impl Write for Plain {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.write(buf)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

impl Encoder for Plain {
    fn finish(mut self: Box<Self>) -> io::Result<()> {
        self.0.flush()
    }
}

/// Un seul fichier compressé, sans conteneur.
struct RawOut {
    encoder: Box<dyn Encoder>,
    used: bool,
}

const ONE_FILE: &str = "ce format ne contient qu'un seul fichier ; choisissez TAR, ZIP ou 7Z";

impl ArchiveWriter for RawOut {
    fn directory(&mut self, _: &Meta) -> Result<()> {
        Err(Error::Invalid(ONE_FILE.into()))
    }

    fn file(&mut self, _: &Meta, data: &mut dyn Read) -> Result<()> {
        if std::mem::replace(&mut self.used, true) {
            return Err(Error::Invalid(ONE_FILE.into()));
        }
        io::copy(data, &mut self.encoder)?;
        Ok(())
    }

    fn symlink(&mut self, _: &Meta, _: &str) -> Result<()> {
        Err(Error::Invalid(ONE_FILE.into()))
    }

    fn finish(self: Box<Self>) -> Result<()> {
        Ok(self.encoder.finish()?)
    }
}

/// Tampon partagé : permet de récupérer une archive fabriquée en mémoire.
#[derive(Clone, Default)]
pub struct MemoryOutput(Arc<Mutex<Cursor<Vec<u8>>>>);

impl MemoryOutput {
    pub fn into_bytes(self) -> Vec<u8> {
        let mut cursor = self.lock();
        std::mem::take(&mut *cursor).into_inner()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Cursor<Vec<u8>>> {
        self.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

impl Write for MemoryOutput {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.lock().write(buf)
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Seek for MemoryOutput {
    fn seek(&mut self, to: io::SeekFrom) -> io::Result<u64> {
        self.lock().seek(to)
    }
}

/// Formats déjà compressés : les recompresser coûte du temps sans rien gagner.
pub(crate) fn already_compressed(path: &str) -> bool {
    const KNOWN: &[&str] = &[
        "jpg", "jpeg", "png", "gif", "webp", "avif", "heic", "mp3", "m4a", "aac", "ogg", "opus",
        "flac", "mp4", "m4v", "mov", "mkv", "webm", "avi", "zip", "7z", "rar", "gz", "bz2", "xz",
        "zst", "lz4", "br", "jar", "apk", "docx", "xlsx", "pptx", "odt", "ods", "odp", "epub", "woff2",
    ];
    path.rsplit_once('.').is_some_and(|(_, ext)| {
        let ext = ext.to_ascii_lowercase();
        KNOWN.contains(&ext.as_str())
    })
}

pub(crate) fn dos_time(modified: Option<i64>) -> Option<time::Wall> {
    modified.and_then(time::unix_to_local)
}
