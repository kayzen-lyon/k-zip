use super::{Flow, ReadCtx, Walk, content_reader};
use crate::{Entry, EntryKind, Error, Result};
use std::io::Read;
use tar::EntryType;

pub struct Tar;

impl Walk for Tar {
    fn walk(
        &self,
        ctx: &ReadCtx,
        visit: &mut dyn FnMut(Entry, &mut dyn Read) -> Result<Flow>,
    ) -> Result<()> {
        let mut archive = tar::Archive::new(content_reader(ctx)?);
        let mut index = 0;
        for item in archive.entries()? {
            let mut item = item?;
            let kind = match item.header().entry_type() {
                EntryType::Regular | EntryType::Continuous | EntryType::GNUSparse => EntryKind::File,
                EntryType::Directory => EntryKind::Directory,
                EntryType::Symlink => EntryKind::Symlink,
                EntryType::Link => EntryKind::Hardlink,
                EntryType::XGlobalHeader | EntryType::XHeader => continue,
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
            if visit(entry, &mut item)? == Flow::Stop {
                return Ok(());
            }
        }
        if index == 0 && ctx.source.len() < 512 {
            return Err(Error::Corrupt("archive TAR vide".into()));
        }
        Ok(())
    }
}
