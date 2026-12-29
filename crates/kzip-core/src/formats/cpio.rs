use super::{Flow, ReadCtx, Walk, content_reader};
use crate::{Entry, EntryKind, Result};
use std::io::{self, Read};

pub struct Cpio;

const MAX_LINK: u64 = 4096;

impl Walk for Cpio {
    fn walk(
        &self,
        ctx: &ReadCtx,
        visit: &mut dyn FnMut(Entry, &mut dyn Read) -> Result<Flow>,
    ) -> Result<()> {
        walk_cpio(content_reader(ctx)?, visit)
    }
}

pub(super) fn walk_cpio<'a>(
    input: Box<dyn Read + 'a>,
    visit: &mut dyn FnMut(Entry, &mut dyn Read) -> Result<Flow>,
) -> Result<()> {
    let mut input = input;
    let mut index = 0;
    loop {
        let mut item = cpio::NewcReader::new(input)?;
        let header = item.entry();
        if header.is_trailer() {
            return Ok(());
        }
        let mode = header.mode();
        let mut entry = Entry {
            size: Some(u64::from(header.file_size())),
            modified: Some(i64::from(header.mtime())),
            mode: Some(mode),
            ..Entry::new(index, header.name(), Entry::kind_from_mode(mode))
        };
        index += 1;
        if entry.kind == EntryKind::Symlink {
            let mut target = Vec::new();
            (&mut item).take(MAX_LINK).read_to_end(&mut target)?;
            entry.link_target = Some(String::from_utf8_lossy(&target).into_owned());
        }
        if visit(entry, &mut item)? == Flow::Stop {
            return Ok(());
        }
        io::copy(&mut item, &mut io::sink())?;
        input = item.finish()?;
    }
}
