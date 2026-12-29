use super::{Adapter, Flow, Quirk, ReadCtx, Sink};
use crate::source::ReadSeek;
use crate::{Entry, EntryKind, Error, LimitKind, Result, Source, detect, time};
use sevenz_rust2::{ArchiveEntry, ArchiveReader, EntryDecision, Password};
use std::io::{self, Read, Seek, SeekFrom};

pub struct SevenZ;

const MAX_LINK: u64 = 4096;
/// Bit des attributs Windows qui annonce un mode Unix dans les 16 bits de poids fort.
const UNIX_EXTENSION: u32 = 0x8000;

fn map_err(error: sevenz_rust2::Error, ctx: &ReadCtx) -> Error {
    use sevenz_rust2::Error as E;
    if let Some(ours) = Error::find_in(&error) {
        return ours;
    }
    match error {
        E::Io(e, _) => e.into(),
        E::PasswordRequired => Error::PasswordRequired,
        E::MaybeBadPassword(_) if ctx.password.is_none() => Error::PasswordRequired,
        E::MaybeBadPassword(_) => Error::BadPassword,
        E::UnsupportedCompressionMethod(m) => Error::UnsupportedFeature(m),
        E::MaxMemLimited { max_kb, .. } => {
            ctx.guard.trip(LimitKind::Memory, max_kb as u64 * 1024)
        }
        // Un mauvais mot de passe donne des octets au hasard, donc une somme fausse.
        E::ChecksumVerificationFailed | E::NextHeaderCrcMismatch if ctx.password.is_some() => {
            Error::BadPassword
        }
        other => Error::corrupt(other),
    }
}

/// Décale l'origine d'un flux : l'archive d'un auto-extractible commence plus loin.
struct Offset {
    inner: Box<dyn ReadSeek>,
    start: u64,
}

impl Read for Offset {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.inner.read(buf)
    }
}

impl Seek for Offset {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let absolute = match to {
            SeekFrom::Start(n) => SeekFrom::Start(n.saturating_add(self.start)),
            other => other,
        };
        let position = self.inner.seek(absolute)?;
        position.checked_sub(self.start).ok_or_else(|| io::ErrorKind::InvalidInput.into())
    }
}

fn start_offset(source: &Source) -> Result<u64> {
    Ok(detect::sevenz_offset(&mut source.open()?)?)
}

fn open(ctx: &ReadCtx) -> Result<ArchiveReader<Offset>> {
    let start = start_offset(ctx.source)?;
    let mut inner = ctx.source.open()?;
    inner.seek(SeekFrom::Start(start))?;
    let password = ctx.password.map_or_else(Password::empty, Password::new);
    let limit = usize::try_from(ctx.guard.limits().max_memory_bytes / 1024).unwrap_or(usize::MAX);
    ArchiveReader::new_with_memory_limit(Offset { inner, start }, password, limit)
        .map_err(|e| map_err(e, ctx))
}

fn describe(index: usize, raw: &ArchiveEntry, encrypted: bool) -> Entry {
    let mode = (raw.has_windows_attributes && raw.windows_attributes & UNIX_EXTENSION != 0)
        .then_some(raw.windows_attributes >> 16);
    let kind = if raw.is_directory {
        EntryKind::Directory
    } else {
        mode.map_or(EntryKind::File, Entry::kind_from_mode)
    };
    Entry {
        size: Some(raw.size),
        compressed_size: (raw.compressed_size > 0).then_some(raw.compressed_size),
        encrypted,
        modified: raw
            .has_last_modified_date
            .then(|| time::filetime_to_unix(raw.last_modified_date.into())),
        mode,
        crc32: raw.has_crc.then_some(raw.crc as u32),
        ..Entry::new(index, raw.name.clone(), kind)
    }
}

fn entries(reader: &ArchiveReader<Offset>) -> Vec<Entry> {
    let archive = reader.archive();
    archive
        .files
        .iter()
        .enumerate()
        .map(|(i, raw)| describe(i, raw, archive.is_file_encrypted(i)))
        .collect()
}

impl Adapter for SevenZ {
    fn list(&self, ctx: &ReadCtx) -> Result<Vec<Entry>> {
        let list = entries(&open(ctx)?);
        for _ in &list {
            ctx.guard.count_entry()?;
        }
        Ok(list)
    }

    fn read(
        &self,
        ctx: &ReadCtx,
        wanted: &dyn Fn(&Entry) -> bool,
        sink: &mut dyn Sink,
    ) -> Result<()> {
        let mut reader = open(ctx)?;
        let list = entries(&reader);
        if ctx.password.is_none() && list.iter().any(|e| e.encrypted && wanted(e)) {
            return Err(Error::PasswordRequired);
        }
        let last = list.iter().rposition(wanted);
        let Some(last) = last else { return Ok(()) };
        // La bibliothèque rend les entrées dans l'ordre du flux, puis celles sans
        // contenu. On retrouve l'indice par l'adresse de l'entrée dans la liste.
        let base = reader.archive().files.as_ptr() as usize;
        let mut remaining = list[..=last].iter().filter(|e| wanted(e)).count();
        let mut failure: Option<Error> = None;

        let outcome = reader.for_each_entries_with_decision(|raw, data| {
            let index = (std::ptr::from_ref(raw) as usize).wrapping_sub(base)
                / std::mem::size_of::<ArchiveEntry>();
            let Some(entry) = list.get(index) else {
                return Err(sevenz_rust2::Error::Other("entrée hors de la liste".into()));
            };
            let step = visit(ctx, entry, data, wanted, sink);
            match step {
                Ok(seen) => {
                    remaining -= usize::from(seen.0);
                    Ok(if seen.1 == Flow::Stop || remaining == 0 {
                        EntryDecision::Stop
                    } else {
                        EntryDecision::Continue
                    })
                }
                Err(e) => {
                    failure = Some(e);
                    Err(sevenz_rust2::Error::Other("arrêt demandé".into()))
                }
            }
        });
        match failure {
            Some(error) => Err(error),
            None => outcome.map_err(|e| map_err(e, ctx)),
        }
    }

    fn quirks(&self, source: &Source) -> Result<Vec<Quirk>> {
        Ok(if start_offset(source)? > 0 { vec![Quirk::PrefixData] } else { Vec::new() })
    }
}

/// Rend (entrée voulue, suite à donner).
fn visit(
    ctx: &ReadCtx,
    entry: &Entry,
    data: &mut dyn Read,
    wanted: &dyn Fn(&Entry) -> bool,
    sink: &mut dyn Sink,
) -> Result<(bool, Flow)> {
    ctx.guard.count_entry()?;
    // Un bloc compact oblige à décoder ce qui précède : même ignoré, ça se compte.
    let mut data = ctx.guard.wrap(data);
    if !wanted(entry) {
        io::copy(&mut data, &mut io::sink())?;
        return Ok((false, Flow::Continue));
    }
    if entry.kind == EntryKind::Symlink {
        let mut target = Vec::new();
        data.take(MAX_LINK).read_to_end(&mut target)?;
        let link = Entry {
            link_target: Some(String::from_utf8_lossy(&target).into_owned()),
            ..entry.clone()
        };
        return Ok((true, sink.entry(&link, &mut io::empty())?));
    }
    Ok((true, sink.entry(entry, &mut data)?))
}
