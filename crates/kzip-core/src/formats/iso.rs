use super::{Adapter, Flow, ReadCtx, Sink};
use crate::source::ReadSeek;
use crate::{Entry, EntryKind, Error, LimitKind, Result};
use hadris_iso::sync::read::{DirEntry, IsoImage};
use std::collections::HashSet;
use std::io::{self, Read, Seek, SeekFrom};

/// Image ISO 9660, avec noms longs Joliet et Rock Ridge.
pub struct Iso;

const SECTOR: u64 = 2048;
const MAX_DEPTH: usize = 64;

struct Item {
    entry: Entry,
    extents: Vec<(u64, u64)>,
}

fn name_of(entry: &DirEntry, joliet: bool) -> String {
    if let Some(name) = entry.rrip.as_ref().and_then(|r| r.alternate_name.clone()) {
        return name;
    }
    let raw = entry.name();
    let name = if joliet {
        let units: Vec<u16> =
            raw.as_chunks::<2>().0.iter().map(|b| u16::from_be_bytes(*b)).collect();
        String::from_utf16_lossy(&units)
    } else {
        String::from_utf8_lossy(raw).into_owned()
    };
    // « LISEZMOI.TXT;1 » : le numéro de version ne fait pas partie du nom.
    match name.rsplit_once(';') {
        Some((base, v)) if !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()) => {
            base.trim_end_matches('.').to_owned()
        }
        _ => name,
    }
}

/// Sept octets : année depuis 1900, mois, jour, heure, minute, seconde, puis
/// décalage avec UTC en quarts d'heure.
fn modified_of(entry: &DirEntry) -> Option<i64> {
    let [year, month, day, hour, minute, second, offset] =
        bytemuck::cast::<_, [u8; 7]>(entry.header().date_time);
    let date = chrono::NaiveDate::from_ymd_opt(1900 + i32::from(year), month.into(), day.into())?;
    let wall = date.and_hms_opt(hour.into(), minute.into(), second.into())?;
    Some(wall.and_utc().timestamp() - i64::from(offset.cast_signed()) * 15 * 60)
}

fn walk(ctx: &ReadCtx) -> Result<Vec<Item>> {
    let image = IsoImage::open(ctx.source.open()?).map_err(Error::corrupt)?;
    let rock_ridge = image.supports_rrip();
    let root = if rock_ridge {
        image.root_dir()
    } else {
        image
            .root_dirs()
            .try_best_choice()
            .ok_or_else(|| Error::Corrupt("image ISO sans dossier racine".into()))?
    };
    let joliet = format!("{:?}", root.entry_type()).contains("Joliet");
    let mut items = Vec::new();
    // Une image piégée peut faire pointer un dossier sur son parent.
    let mut visited = HashSet::new();
    let mut stack = vec![(root.dir_ref(), String::new(), 0_usize)];
    while let Some((dir, prefix, depth)) = stack.pop() {
        if depth > MAX_DEPTH {
            return Err(ctx.guard.trip(LimitKind::Nesting, MAX_DEPTH as u64));
        }
        if !visited.insert(format!("{dir:?}")) {
            continue;
        }
        for found in image.open_dir(dir).entries() {
            let found = found.map_err(Error::corrupt)?;
            if found.is_special() {
                continue;
            }
            ctx.guard.count_entry()?;
            let path = format!("{prefix}{}", name_of(&found, joliet));
            let link = found.rrip.as_ref().and_then(|r| r.symlink_target.clone());
            let kind = match (&link, found.is_directory()) {
                (Some(_), _) => EntryKind::Symlink,
                (None, true) => EntryKind::Directory,
                (None, false) => EntryKind::File,
            };
            if kind == EntryKind::Directory {
                let child = found.as_dir_ref(&image).map_err(Error::corrupt)?;
                stack.push((child, format!("{path}/"), depth + 1));
            }
            let entry = Entry {
                size: Some(if kind == EntryKind::File { found.total_size() } else { 0 }),
                modified: modified_of(&found),
                link_target: link,
                ..Entry::new(items.len(), path, kind)
            };
            let extents = found
                .extents()
                .map(|e| (e.sector.0 as u64 * SECTOR, u64::from(e.length)))
                .collect();
            items.push(Item { entry, extents });
        }
    }
    Ok(items)
}

struct Extents<'a> {
    source: &'a mut Box<dyn ReadSeek>,
    rest: std::vec::IntoIter<(u64, u64)>,
    left: u64,
}

impl Read for Extents<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        while self.left == 0 {
            let Some((start, len)) = self.rest.next() else { return Ok(0) };
            self.source.seek(SeekFrom::Start(start))?;
            self.left = len;
        }
        let room = usize::try_from(self.left).unwrap_or(usize::MAX).min(buf.len());
        let n = self.source.read(&mut buf[..room])?;
        if n == 0 && room > 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        self.left -= n as u64;
        Ok(n)
    }
}

impl Adapter for Iso {
    fn list(&self, ctx: &ReadCtx) -> Result<Vec<Entry>> {
        Ok(walk(ctx)?.into_iter().map(|item| item.entry).collect())
    }

    fn read(
        &self,
        ctx: &ReadCtx,
        wanted: &dyn Fn(&Entry) -> bool,
        sink: &mut dyn Sink,
    ) -> Result<()> {
        let items = walk(ctx)?;
        let mut source = ctx.source.open()?;
        for item in items.into_iter().filter(|i| wanted(&i.entry)) {
            let extents = if item.entry.is_file() { item.extents } else { Vec::new() };
            let data = Extents { source: &mut source, rest: extents.into_iter(), left: 0 };
            if sink.entry(&item.entry, &mut ctx.guard.wrap(data))? == Flow::Stop {
                break;
            }
        }
        Ok(())
    }
}
