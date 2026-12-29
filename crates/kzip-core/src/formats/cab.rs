use super::{Adapter, Flow, ReadCtx, Sink};
use crate::source::ReadSeek;
use crate::{Entry, EntryKind, Result, time};

pub struct Cab;

fn entries(cabinet: &cab::Cabinet<Box<dyn ReadSeek>>) -> Vec<Entry> {
    cabinet
        .folder_entries()
        .flat_map(|folder| {
            let method = format!("{:?}", folder.compression_type());
            folder.file_entries().map(move |f| (method.clone(), f))
        })
        .enumerate()
        .map(|(index, (method, file))| Entry {
            size: Some(u64::from(file.uncompressed_size())),
            modified: file.datetime().and_then(|d| {
                time::local_to_unix(
                    (d.year(), u32::from(u8::from(d.month())), u32::from(d.day())),
                    (u32::from(d.hour()), u32::from(d.minute()), u32::from(d.second())),
                )
            }),
            method: Some(method),
            ..Entry::new(index, file.name(), EntryKind::File)
        })
        .collect()
}

impl Adapter for Cab {
    fn list(&self, ctx: &ReadCtx) -> Result<Vec<Entry>> {
        let list = entries(&cab::Cabinet::new(ctx.source.open()?)?);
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
        let mut cabinet = cab::Cabinet::new(ctx.source.open()?)?;
        for entry in entries(&cabinet) {
            ctx.guard.count_entry()?;
            if !wanted(&entry) {
                continue;
            }
            let flow = match cabinet.read_file(&entry.path) {
                Ok(file) => sink.entry(&entry, &mut ctx.guard.wrap(file))?,
                Err(e) => sink.failed(&entry, e.into())?,
            };
            if flow == Flow::Stop {
                break;
            }
        }
        Ok(())
    }
}
