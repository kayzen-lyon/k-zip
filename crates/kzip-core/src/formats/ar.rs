use super::{Flow, ReadCtx, Walk, content_reader};
use crate::{Entry, EntryKind, Result};
use std::io::Read;

/// Conteneur « ar » : paquets Debian et bibliothèques statiques.
pub struct Ar;

impl Walk for Ar {
    fn walk(
        &self,
        ctx: &ReadCtx,
        visit: &mut dyn FnMut(Entry, &mut dyn Read) -> Result<Flow>,
    ) -> Result<()> {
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
