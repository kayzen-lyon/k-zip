use super::{Flow, ReadCtx, Walk, content_reader};
use crate::{Entry, EntryKind, Error, Result};
use std::cell::Cell;
use std::io::{self, Read};
use tar::EntryType;

pub struct Tar;

/// Noms longs et attributs qu'un en-tête peut réclamer. La bibliothèque les charge
/// entièrement en mémoire : sans ce plafond, un petit fichier en demanderait des Go.
const MAX_HEADERS: u64 = 4 * 1024 * 1024;

/// Compte ce que la bibliothèque lit entre deux fichiers.
struct Headers<'a, R> {
    inner: R,
    budget: &'a Cell<u64>,
}

impl<R: Read> Read for Headers<'_, R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.inner.read(buf)?;
        let left = self.budget.get();
        if n as u64 > left {
            return Err(Error::Corrupt("en-têtes TAR démesurés".into()).into());
        }
        self.budget.set(left - n as u64);
        Ok(n)
    }
}

impl Walk for Tar {
    fn walk(
        &self,
        ctx: &ReadCtx,
        visit: &mut dyn FnMut(Entry, &mut dyn Read) -> Result<Flow>,
    ) -> Result<()> {
        let budget = Cell::new(MAX_HEADERS);
        let mut archive = tar::Archive::new(Headers { inner: content_reader(ctx)?, budget: &budget });
        let mut index = 0;
        for item in archive.entries()? {
            let mut item = item?;
            // Un fichier laissé de côté est sauté au tour suivant : cela reste permis.
            let raw = item.header().entry_size().unwrap_or(0);
            let sparse = item.header().entry_type() == EntryType::GNUSparse;
            let ahead = if sparse { raw } else { raw.max(item.size()) };
            let kind = match item.header().entry_type() {
                EntryType::Regular | EntryType::Continuous | EntryType::GNUSparse => EntryKind::File,
                EntryType::Directory => EntryKind::Directory,
                EntryType::Symlink => EntryKind::Symlink,
                EntryType::Link => EntryKind::Hardlink,
                EntryType::XGlobalHeader | EntryType::XHeader => {
                    budget.set(ahead.min(MAX_HEADERS) + MAX_HEADERS);
                    continue;
                }
                _ => EntryKind::Special,
            };
            let path = String::from_utf8_lossy(&item.path_bytes()).into_owned();
            // Les très vieux TAR marquent un dossier par une simple barre finale.
            let kind = if kind == EntryKind::File && path.ends_with('/') { EntryKind::Directory } else { kind };
            let entry = Entry {
                size: Some(item.size()),
                modified: item.header().mtime().ok().and_then(|t| i64::try_from(t).ok()),
                mode: item.header().mode().ok(),
                link_target: item.link_name_bytes().map(|b| String::from_utf8_lossy(&b).into_owned()),
                method: ctx.format.codec.map(|c| c.extension().to_uppercase()),
                ..Entry::new(index, path, kind)
            };
            index += 1;
            budget.set(u64::MAX);
            let flow = if sparse {
                // Les trous sont fabriqués par la bibliothèque : il faut les compter ici.
                visit(entry, &mut ctx.guard.wrap(&mut item))?
            } else {
                visit(entry, &mut item)?
            };
            if flow == Flow::Stop {
                return Ok(());
            }
            budget.set(ahead.saturating_add(MAX_HEADERS));
        }
        if index == 0 && ctx.source.len() < 512 {
            return Err(Error::Corrupt("archive TAR vide".into()));
        }
        Ok(())
    }
}
