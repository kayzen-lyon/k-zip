use super::{Flow, ReadCtx, Walk, content_reader};
use crate::{Entry, EntryKind, Error, Result};
use std::io::{Read, Seek, SeekFrom};

/// Conteneur « ar » : paquets Debian et bibliothèques statiques.
pub struct Ar;

const MAGIC: u64 = 8;
const HEADER: usize = 60;
const MAX_NAMES: u64 = 16 * 1024 * 1024;
const MAX_NAME: u64 = 64 * 1024;

fn number(field: &[u8]) -> Option<u64> {
    std::str::from_utf8(field).ok()?.trim_end().parse().ok()
}

/// La bibliothèque réserve la mémoire annoncée avant de lire, et se fie aux positions
/// de noms : on vérifie donc tous les en-têtes d'abord.
fn check(ctx: &ReadCtx) -> Result<()> {
    let bad = || Error::Corrupt("en-tête « ar » incohérent".into());
    let len = ctx.source.len();
    let mut input = ctx.source.open()?;
    let (mut at, mut names) = (MAGIC, 0);
    while at < len {
        ctx.guard.check()?;
        input.seek(SeekFrom::Start(at))?;
        let mut header = [0; HEADER];
        input.read_exact(&mut header).map_err(|_| bad())?;
        let size = number(&header[48..58]).ok_or_else(bad)?;
        let body = at + HEADER as u64;
        if size > len.saturating_sub(body) {
            return Err(bad());
        }
        if header.starts_with(b"//") {
            if size > MAX_NAMES {
                return Err(bad());
            }
            names = size;
        } else if header.starts_with(b"#1/") {
            let name = number(&header[3..16]).ok_or_else(bad)?;
            if name > MAX_NAME.min(size) {
                return Err(bad());
            }
        } else if header[0] == b'/' && header[1].is_ascii_digit()
            && number(&header[1..16]).is_none_or(|index| index >= names)
        {
            return Err(bad());
        }
        at = (body + size).next_multiple_of(2);
    }
    Ok(())
}

impl Walk for Ar {
    fn walk(
        &self,
        ctx: &ReadCtx,
        visit: &mut dyn FnMut(Entry, &mut dyn Read) -> Result<Flow>,
    ) -> Result<()> {
        check(ctx)?;
        let mut archive = ::ar::Archive::new(content_reader(ctx)?);
        let mut index = 0;
        while let Some(item) = archive.next_entry() {
            let mut item = item?;
            let header = item.header();
            let entry = Entry {
                size: Some(header.size()),
                modified: i64::try_from(header.mtime()).ok(),
                mode: Some(header.mode()),
                ..Entry::new(index, String::from_utf8_lossy(header.identifier()), EntryKind::File)
            };
            index += 1;
            if visit(entry, &mut item)? == Flow::Stop {
                break;
            }
        }
        Ok(())
    }
}
