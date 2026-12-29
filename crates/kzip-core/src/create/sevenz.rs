use super::{ArchiveWriter, Meta, Output, WriteOptions};
use crate::{Error, Result, time};
use sevenz_rust2::encoder_options::{AesEncoderOptions, Lzma2Options};
use sevenz_rust2::{ArchiveEntry, ArchiveWriter as Writer, EncoderConfiguration, EncoderMethod, SourceReader};
use std::io::{Cursor, Read, Write};

/// Un bloc « solide » mutualise le dictionnaire entre petits fichiers.
const SOLID_BLOCK: u64 = 64 * 1024 * 1024;
const SMALL_FILE: u64 = 16 * 1024 * 1024;

pub struct SevenZOut {
    out: Writer<Box<dyn Output>>,
    block: Vec<(ArchiveEntry, Vec<u8>)>,
    block_bytes: u64,
}

fn map_err(error: sevenz_rust2::Error) -> Error {
    Error::find_in(&error).unwrap_or_else(|| match error {
        sevenz_rust2::Error::Io(e, _) => e.into(),
        other => Error::corrupt(other),
    })
}

impl SevenZOut {
    pub fn new(output: Box<dyn Output>, options: &WriteOptions) -> Result<Self> {
        let mut out = Writer::new(output).map_err(map_err)?;
        let mut methods: Vec<EncoderConfiguration> = Vec::new();
        if let Some(password) = &options.password {
            methods.push(AesEncoderOptions::new(password.as_str().into()).into());
        }
        methods.push(if options.level == 0 {
            EncoderMethod::COPY.into()
        } else {
            let level = u32::from(options.level);
            let threads = options.worker_count();
            if threads > 1 {
                Lzma2Options::from_level_mt(level, threads, 1 << 24).into()
            } else {
                Lzma2Options::from_level(level).into()
            }
        });
        out.set_content_methods(methods);
        out.set_encrypt_header(options.encrypt_names);
        Ok(Self { out, block: Vec::new(), block_bytes: 0 })
    }

    fn flush_block(&mut self) -> Result<()> {
        if self.block.is_empty() {
            return Ok(());
        }
        self.block_bytes = 0;
        let (entries, readers) = std::mem::take(&mut self.block)
            .into_iter()
            .map(|(entry, data)| (entry, SourceReader::new(Cursor::new(data))))
            .unzip();
        self.out.push_archive_entries(entries, readers).map_err(map_err)?;
        Ok(())
    }
}

fn describe(meta: &Meta, directory: bool, kind_bits: u32) -> ArchiveEntry {
    let mut entry = if directory {
        ArchiveEntry::new_directory(&meta.path)
    } else {
        ArchiveEntry::new_file(&meta.path)
    };
    if let Some(filetime) = meta.modified.and_then(time::unix_to_filetime) {
        entry.last_modified_date = filetime.into();
        entry.has_last_modified_date = true;
    }
    if let Some(mode) = meta.mode {
        let dos = if directory { 0x10 } else { 0x20 };
        entry.has_windows_attributes = true;
        entry.windows_attributes = dos | 0x8000 | ((kind_bits | (mode & 0o777)) << 16);
    }
    entry
}

impl ArchiveWriter for SevenZOut {
    fn directory(&mut self, meta: &Meta) -> Result<()> {
        let entry = describe(meta, true, 0o040_000);
        self.out.push_archive_entry::<&[u8]>(entry, None).map_err(map_err)?;
        Ok(())
    }

    fn file(&mut self, meta: &Meta, data: &mut dyn Read) -> Result<()> {
        let entry = describe(meta, false, 0o100_000);
        if meta.size == Some(0) {
            self.out.push_archive_entry::<&[u8]>(entry, None).map_err(map_err)?;
            return Ok(());
        }
        if !meta.size.is_some_and(|s| s <= SMALL_FILE) {
            self.flush_block()?;
            self.out.push_archive_entry(entry, Some(data)).map_err(map_err)?;
            return Ok(());
        }
        let mut content = Vec::new();
        data.read_to_end(&mut content)?;
        self.block_bytes += content.len() as u64;
        self.block.push((entry, content));
        if self.block_bytes >= SOLID_BLOCK {
            self.flush_block()?;
        }
        Ok(())
    }

    fn symlink(&mut self, meta: &Meta, target: &str) -> Result<()> {
        let meta = Meta { mode: Some(0o777), ..meta.clone() };
        let entry = describe(&meta, false, 0o120_000);
        self.block.push((entry, target.as_bytes().to_vec()));
        Ok(())
    }

    fn finish(mut self: Box<Self>) -> Result<()> {
        self.flush_block()?;
        self.out.finish()?.flush()?;
        Ok(())
    }
}
