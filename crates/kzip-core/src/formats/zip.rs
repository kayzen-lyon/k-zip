use super::{Adapter, Flow, Quirk, ReadCtx, Sink};
use crate::source::ReadSeek;
use crate::{Codec, Entry, EntryKind, Error, LimitKind, Result, Source, time};
use std::io::{Read, Seek, SeekFrom};
use zip::read::{ZipFile, ZipReadOptions};
use zip::result::ZipError;
use zip::{CompressionMethod, ExtraField, ZipArchive};

pub struct Zip;

/// Longueur maximale lue pour la cible d'un lien.
const MAX_LINK: u64 = 4096;

pub(crate) fn map_err(error: ZipError) -> Error {
    match error {
        ZipError::Io(e) => e.into(),
        ZipError::InvalidPassword => Error::BadPassword,
        ZipError::UnsupportedArchive(m) if m.to_lowercase().contains("password") => {
            Error::PasswordRequired
        }
        ZipError::UnsupportedArchive(m) => Error::UnsupportedFeature(m.to_owned()),
        ZipError::CompressionMethodNotSupported(n) => {
            Error::UnsupportedFeature(format!("méthode de compression ZIP n° {n}"))
        }
        other => Error::corrupt(other),
    }
}

fn open(source: &Source) -> Result<ZipArchive<Box<dyn ReadSeek>>> {
    ZipArchive::new(source.open()?).map_err(map_err)
}

fn modified<R: Read>(file: &ZipFile<'_, R>) -> Option<i64> {
    // Le champ étendu est en UTC et à la seconde près : il passe avant la date DOS.
    let extended = file.extra_data_fields().find_map(|f| match f {
        ExtraField::ExtendedTimestamp(t) => t.mod_time(),
        _ => None,
    });
    if let Some(t) = extended {
        return Some(i64::from(t));
    }
    let d = file.last_modified()?;
    time::local_to_unix(
        (i32::from(d.year()), u32::from(d.month()), u32::from(d.day())),
        (u32::from(d.hour()), u32::from(d.minute()), u32::from(d.second())),
    )
}

fn describe<R: Read>(index: usize, file: &ZipFile<'_, R>) -> Entry {
    let path = match file.name() {
        Ok(name) => name.into_owned(),
        Err(_) => String::from_utf8_lossy(file.name_raw()).into_owned(),
    };
    let kind = if file.is_dir() {
        EntryKind::Directory
    } else if file.is_symlink() {
        EntryKind::Symlink
    } else {
        EntryKind::File
    };
    Entry {
        size: Some(file.size()),
        compressed_size: Some(file.compressed_size()),
        encrypted: file.encrypted(),
        modified: modified(file),
        mode: file.unix_mode(),
        method: Some(file.compression().to_string()),
        crc32: Some(file.crc32()),
        ..Entry::new(index, path, kind)
    }
}

impl Adapter for Zip {
    fn list(&self, ctx: &ReadCtx) -> Result<Vec<Entry>> {
        let mut archive = open(ctx.source)?;
        let mut entries = Vec::with_capacity(archive.len().min(4096));
        for index in 0..archive.len() {
            ctx.guard.count_entry()?;
            let file = archive.by_index_raw(index).map_err(map_err)?;
            entries.push(describe(index, &file));
        }
        for entry in entries.iter_mut().filter(|e| e.kind == EntryKind::Symlink && !e.encrypted) {
            if let Ok(file) = archive.by_index(entry.index) {
                entry.link_target = read_link(file).ok();
            }
        }
        Ok(entries)
    }

    fn read(
        &self,
        ctx: &ReadCtx,
        wanted: &dyn Fn(&Entry) -> bool,
        sink: &mut dyn Sink,
    ) -> Result<()> {
        let mut archive = open(ctx.source)?;
        for index in 0..archive.len() {
            ctx.guard.count_entry()?;
            let mut entry = {
                let file = archive.by_index_raw(index).map_err(map_err)?;
                describe(index, &file)
            };
            if !wanted(&entry) {
                continue;
            }
            if entry.encrypted && ctx.password.is_none() && !entry.is_dir() {
                return Err(Error::PasswordRequired);
            }
            // Dans un ZIP en clair, on décode soi-même ce que la bibliothèque lirait sans
            // plafond de mémoire (XZ), ou ne sait pas lire dans un navigateur (Zstandard).
            if entry.is_file() && !entry.encrypted {
                let method = check_method(&mut archive, index, ctx)?;
                if let Some(codec) = method {
                    let raw = archive.by_index_raw(index).map_err(map_err)?;
                    let inner = crate::codec::decoder(codec, Box::new(raw), ctx.guard.limits())?;
                    let mut checked = Checked { inner, hash: flate2::Crc::new(), expected: entry.crc32 };
                    if sink.entry(&entry, &mut ctx.guard.wrap(&mut checked))? == Flow::Stop {
                        break;
                    }
                    continue;
                }
            }
            let options = ZipReadOptions::new().password(ctx.password.map(str::as_bytes));
            let flow = match archive.by_index_with_options(index, options) {
                Err(e) => sink.failed(&entry, map_err(e))?,
                Ok(file) if entry.kind == EntryKind::Symlink => {
                    entry.link_target = Some(read_link(file)?);
                    sink.entry(&entry, &mut std::io::empty())?
                }
                Ok(file) => sink.entry(&entry, &mut ctx.guard.wrap(file))?,
            };
            if flow == Flow::Stop {
                break;
            }
        }
        Ok(())
    }

    fn quirks(&self, source: &Source) -> Result<Vec<Quirk>> {
        let mut archive = open(source)?;
        let mut quirks = Vec::new();
        if archive.has_overlapping_entries().map_err(map_err)? {
            quirks.push(Quirk::OverlappingEntries);
        }
        if archive.validate_header_consistency().is_err() {
            quirks.push(Quirk::InconsistentHeaders);
        }
        if declared_entries(source)?.is_some_and(|n| n > archive.len()) {
            quirks.push(Quirk::HiddenDuplicates);
        }
        if archive.offset() > 0 {
            quirks.push(Quirk::PrefixData);
        }
        Ok(quirks)
    }
}

/// Codec à décoder nous-mêmes, s'il y en a un. Refuse un dictionnaire LZMA démesuré.
fn check_method(archive: &mut ZipArchive<Box<dyn ReadSeek>>, index: usize, ctx: &ReadCtx) -> Result<Option<Codec>> {
    let mut raw = archive.by_index_raw(index).map_err(map_err)?;
    match raw.compression() {
        CompressionMethod::XZ => Ok(Some(Codec::Xz)),
        CompressionMethod::ZSTD if cfg!(all(target_arch = "wasm32", target_os = "unknown")) => Ok(Some(Codec::Zst)),
        CompressionMethod::LZMA => {
            // Version (2 octets), taille des réglages (2), réglages (1), dictionnaire (4).
            let mut head = [0; 9];
            raw.read_exact(&mut head)?;
            let dictionary = u32::from_le_bytes([head[5], head[6], head[7], head[8]]);
            let max = ctx.guard.limits().max_memory_bytes;
            if u64::from(dictionary) > max { Err(ctx.guard.trip(LimitKind::Memory, max)) } else { Ok(None) }
        }
        _ => Ok(None),
    }
}

/// Contrôle la somme à la fin de la lecture, comme le fait la bibliothèque ZIP.
struct Checked<R> {
    inner: R,
    hash: flate2::Crc,
    expected: Option<u32>,
}

impl<R: Read> Read for Checked<R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let n = self.inner.read(buf)?;
        self.hash.update(&buf[..n]);
        if n == 0 && !buf.is_empty() && self.expected.is_some_and(|c| c != self.hash.sum()) {
            return Err(Error::Corrupt("somme de contrôle fausse".into()).into());
        }
        Ok(n)
    }
}

/// Nombre d'entrées annoncé en fin de fichier. `None` au-delà de la limite du ZIP
/// d'origine, où ce champ ne dit plus rien.
///
/// Deux entrées de même nom n'en font qu'une pour la bibliothèque : l'écart entre
/// l'annonce et la lecture révèle le doublon.
fn declared_entries(source: &Source) -> Result<Option<usize>> {
    const TAIL: u64 = 22 + 65_535;
    let mut reader = source.open()?;
    reader.seek(SeekFrom::Start(source.len().saturating_sub(TAIL)))?;
    let mut tail = Vec::new();
    reader.take(TAIL).read_to_end(&mut tail)?;
    let count = tail
        .windows(22)
        .rposition(|w| w.starts_with(b"PK\x05\x06"))
        .map(|at| u16::from_le_bytes([tail[at + 10], tail[at + 11]]));
    Ok(count.filter(|n| *n != u16::MAX).map(usize::from))
}

fn read_link(file: impl Read) -> Result<String> {
    let mut raw = Vec::new();
    file.take(MAX_LINK).read_to_end(&mut raw)?;
    Ok(String::from_utf8_lossy(&raw).into_owned())
}
