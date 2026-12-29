use super::{Flow, ReadCtx, Walk};
use crate::{Entry, EntryKind, Error, Result};
use std::io::{self, Read};

pub struct Lha;

impl Walk for Lha {
    fn walk(
        &self,
        ctx: &ReadCtx,
        visit: &mut dyn FnMut(Entry, &mut dyn Read) -> Result<Flow>,
    ) -> Result<()> {
        let input = io::BufReader::new(ctx.source.open()?);
        let mut reader = delharc::LhaDecodeReader::new(input).map_err(Error::corrupt)?;
        let mut index = 0;
        loop {
            let header = reader.header();
            let kind = if header.is_directory() { EntryKind::Directory } else { EntryKind::File };
            let entry = Entry {
                size: Some(header.original_size),
                compressed_size: Some(header.compressed_size),
                modified: header.parse_last_modified().to_utc().map(|d| d.timestamp()),
                method: Some(String::from_utf8_lossy(&header.compression).into_owned()),
                crc32: None,
                ..Entry::new(index, header.parse_pathname_to_str(), kind)
            };
            index += 1;
            let flow = if entry.is_dir() {
                visit(entry, &mut io::empty())?
            } else if !reader.is_decoder_supported() {
                // Surtout pas un fichier vide : il passerait pour lu, et pour sain.
                let method = entry.method.clone().unwrap_or_default();
                visit(entry, &mut Unsupported(method))?
            } else {
                visit(entry, &mut ctx.guard.wrap(Checked(&mut reader)))?
            };
            if flow == Flow::Stop || !reader.next_file().map_err(Error::corrupt)? {
                return Ok(());
            }
        }
    }
}

/// Contenu que l'on ne sait pas décoder : toute lecture échoue.
struct Unsupported(String);

impl Read for Unsupported {
    fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
        Err(Error::UnsupportedFeature(format!("méthode de compression LHA {}", self.0)).into())
    }
}

/// Vérifie la somme de contrôle quand la lecture arrive au bout.
struct Checked<'a, R: Read>(&'a mut delharc::LhaDecodeReader<R>);

impl<R: Read> Read for Checked<'_, R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.0.read(buf)?;
        if n == 0 && !buf.is_empty() && self.0.is_empty() && !self.0.crc_is_ok() {
            return Err(Error::Corrupt("somme de contrôle LHA fausse".into()).into());
        }
        Ok(n)
    }
}
