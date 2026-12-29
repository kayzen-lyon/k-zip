//! D'où viennent les octets : un fichier, un jeu de volumes ou la mémoire.

use crate::{Error, Result};
use std::io::{self, Cursor, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub trait ReadSeek: Read + Seek + Send {}
impl<T: Read + Seek + Send> ReadSeek for T {}

/// Octets en mémoire partagés sans copie.
#[derive(Clone)]
pub struct SharedBytes(Arc<Vec<u8>>);

impl AsRef<[u8]> for SharedBytes {
    fn as_ref(&self) -> &[u8] {
        &self.0
    }
}

#[derive(Clone)]
enum Kind {
    /// Un seul fichier, ou les morceaux `.001`, `.002`… lus comme un seul.
    Files(Vec<PathBuf>),
    Bytes(SharedBytes),
}

#[derive(Clone)]
pub struct Source {
    kind: Kind,
    name: String,
    len: u64,
}

impl Source {
    pub fn from_path(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        let files = numbered_volumes(path);
        let mut len = 0;
        for file in &files {
            let meta = std::fs::metadata(file)?;
            if meta.is_dir() {
                return Err(Error::Invalid("un dossier n'est pas une archive".into()));
            }
            len += meta.len();
        }
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let name = if files.len() > 1 { strip_volume_suffix(&name) } else { &name };
        Ok(Self { name: name.to_owned(), kind: Kind::Files(files), len })
    }

    pub fn from_bytes(name: impl Into<String>, data: Vec<u8>) -> Self {
        let len = data.len() as u64;
        Self { kind: Kind::Bytes(SharedBytes(Arc::new(data))), name: name.into(), len }
    }

    pub fn open(&self) -> Result<Box<dyn ReadSeek>> {
        Ok(match &self.kind {
            Kind::Bytes(data) => Box::new(Cursor::new(data.clone())),
            Kind::Files(files) => match files.as_slice() {
                [one] => Box::new(std::fs::File::open(one)?),
                many => Box::new(MultiFile::open(many)?),
            },
        })
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn len(&self) -> u64 {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Chemin du premier fichier, quand la source est sur le disque.
    pub fn path(&self) -> Option<&Path> {
        match &self.kind {
            Kind::Files(files) => files.first().map(PathBuf::as_path),
            Kind::Bytes(_) => None,
        }
    }

    /// Nom sans extension d'archive : sert de nom de dossier à l'extraction.
    pub fn stem(&self) -> String {
        archive_stem(&self.name)
    }
}

pub fn archive_stem(name: &str) -> String {
    let lower = name.to_lowercase();
    for double in [".tar.gz", ".tar.bz2", ".tar.xz", ".tar.zst", ".tar.lz4", ".tar.br", ".tar.lzma"] {
        if lower.ends_with(double) && lower.len() > double.len() {
            return name[..name.len() - double.len()].to_owned();
        }
    }
    match name.rfind('.') {
        Some(i) if i > 0 => {
            let base = &name[..i];
            // « album.part1.rar » devient « album ».
            match base.rfind(".part") {
                Some(p) if p > 0 && base[p + 5..].bytes().all(|b| b.is_ascii_digit()) => {
                    base[..p].to_owned()
                }
                _ => base.to_owned(),
            }
        }
        _ => name.to_owned(),
    }
}

fn is_first_volume(name: &str) -> bool {
    matches!(name.rsplit_once('.'), Some((base, "001")) if !base.is_empty())
}

fn strip_volume_suffix(name: &str) -> &str {
    if is_first_volume(name) { &name[..name.len() - 4] } else { name }
}

fn numbered_volumes(path: &Path) -> Vec<PathBuf> {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    if !is_first_volume(&name) {
        return vec![path.to_path_buf()];
    }
    let base = strip_volume_suffix(&name);
    let volumes: Vec<PathBuf> = (1..=999_u32)
        .map(|n| path.with_file_name(format!("{base}.{n:03}")))
        .take_while(|p| p.is_file())
        .collect();
    if volumes.is_empty() { vec![path.to_path_buf()] } else { volumes }
}

/// Plusieurs fichiers vus comme un seul flux continu.
struct MultiFile {
    parts: Vec<(std::fs::File, u64, u64)>,
    len: u64,
    pos: u64,
}

impl MultiFile {
    fn open(paths: &[PathBuf]) -> io::Result<Self> {
        let mut parts = Vec::with_capacity(paths.len());
        let mut start = 0;
        for path in paths {
            let file = std::fs::File::open(path)?;
            let len = file.metadata()?.len();
            parts.push((file, start, len));
            start += len;
        }
        Ok(Self { parts, len: start, pos: 0 })
    }
}

impl Read for MultiFile {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let pos = self.pos;
        let Some((file, start, len)) =
            self.parts.iter_mut().find(|(_, start, len)| pos >= *start && pos < *start + *len)
        else {
            return Ok(0);
        };
        file.seek(SeekFrom::Start(pos - *start))?;
        let room = usize::try_from(*start + *len - pos).unwrap_or(usize::MAX).min(buf.len());
        let n = file.read(&mut buf[..room])?;
        self.pos += n as u64;
        Ok(n)
    }
}

impl Seek for MultiFile {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let target = match to {
            SeekFrom::Start(n) => i128::from(n),
            SeekFrom::End(n) => i128::from(self.len) + i128::from(n),
            SeekFrom::Current(n) => i128::from(self.pos) + i128::from(n),
        };
        self.pos = u64::try_from(target)
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "position invalide"))?;
        Ok(self.pos)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nom_sans_extension() {
        assert_eq!(archive_stem("photos.tar.gz"), "photos");
        assert_eq!(archive_stem("album.part01.rar"), "album");
        assert_eq!(archive_stem("rapport.v2.zip"), "rapport.v2");
        assert_eq!(archive_stem(".zip"), ".zip");
    }
}
