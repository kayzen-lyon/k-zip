use super::{ArchiveWriter, Meta};
use crate::codec::Encoder;
use crate::{Error, Result};
use std::io::{self, Read, Write};
use tar::{Builder, EntryType, Header};

pub struct TarOut {
    builder: Builder<Box<dyn Encoder>>,
}

impl TarOut {
    pub fn new(encoder: Box<dyn Encoder>) -> Self {
        Self { builder: Builder::new(encoder) }
    }
}

fn header(meta: &Meta, kind: EntryType, size: u64) -> Header {
    let mut header = Header::new_gnu();
    header.set_entry_type(kind);
    header.set_size(size);
    header.set_mtime(meta.modified.and_then(|s| u64::try_from(s).ok()).unwrap_or(0));
    let default = if kind == EntryType::Directory { 0o755 } else { 0o644 };
    header.set_mode(meta.mode.map_or(default, |m| m & 0o777));
    header.set_uid(0);
    header.set_gid(0);
    header
}

/// Vérifie que la source fournit exactement la taille annoncée.
struct Exact<'a> {
    inner: &'a mut dyn Read,
    left: u64,
}

impl Read for Exact<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let room = usize::try_from(self.left).unwrap_or(usize::MAX).min(buf.len());
        let n = self.inner.read(&mut buf[..room])?;
        if n == 0 && room > 0 {
            return Err(Error::Corrupt("fichier plus court qu'annoncé".into()).into());
        }
        self.left -= n as u64;
        Ok(n)
    }
}

impl ArchiveWriter for TarOut {
    fn directory(&mut self, meta: &Meta) -> Result<()> {
        let mut header = header(meta, EntryType::Directory, 0);
        let path = format!("{}/", meta.path.trim_end_matches('/'));
        Ok(self.builder.append_data(&mut header, path, io::empty())?)
    }

    fn file(&mut self, meta: &Meta, data: &mut dyn Read) -> Result<()> {
        // TAR écrit la taille avant le contenu : sans elle, il faut d'abord tout lire.
        let Some(size) = meta.size else {
            return self.file_of_unknown_size(meta, data);
        };
        let mut header = header(meta, EntryType::Regular, size);
        let exact = Exact { inner: data, left: size };
        Ok(self.builder.append_data(&mut header, &meta.path, exact)?)
    }

    fn symlink(&mut self, meta: &Meta, target: &str) -> Result<()> {
        let mut header = header(meta, EntryType::Symlink, 0);
        Ok(self.builder.append_link(&mut header, &meta.path, target)?)
    }

    fn finish(self: Box<Self>) -> Result<()> {
        let mut encoder = self.builder.into_inner()?;
        encoder.flush()?;
        Ok(encoder.finish()?)
    }
}

impl TarOut {
    #[cfg(feature = "native")]
    fn file_of_unknown_size(&mut self, meta: &Meta, data: &mut dyn Read) -> Result<()> {
        use std::io::Seek;
        let mut spool = tempfile::tempfile()?;
        let size = io::copy(data, &mut spool)?;
        spool.rewind()?;
        self.file(&Meta { size: Some(size), ..meta.clone() }, &mut spool)
    }

    #[cfg(not(feature = "native"))]
    fn file_of_unknown_size(&mut self, meta: &Meta, data: &mut dyn Read) -> Result<()> {
        let mut spool = Vec::new();
        let size = data.read_to_end(&mut spool)? as u64;
        self.file(&Meta { size: Some(size), ..meta.clone() }, &mut spool.as_slice())
    }
}
