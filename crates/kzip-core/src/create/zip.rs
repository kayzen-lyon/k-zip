use super::{ArchiveWriter, Meta, Output, WriteOptions, ZipMethod, already_compressed, dos_time};
use crate::formats::zip_error;
use crate::{Error, Result};
use std::io::{self, Cursor, Read, Write};
use zip::write::{ExtendedFileOptions, FileOptions};
use zip::{AesMode, CompressionMethod, DateTime, ZipArchive, ZipWriter};

/// Au-delà, un fichier est compressé au fil de l'eau plutôt qu'en mémoire.
const SMALL_FILE: u64 = 16 * 1024 * 1024;
/// Volume accumulé avant de lancer une fournée en parallèle.
const BATCH: u64 = 64 * 1024 * 1024;
/// Marge avant la limite des 4 Go du ZIP d'origine.
const ZIP64_FROM: u64 = 0xF000_0000;

pub struct ZipOut {
    out: ZipWriter<Box<dyn Output>>,
    options: WriteOptions,
    batch: Vec<(Meta, Vec<u8>)>,
    batch_bytes: u64,
}

impl ZipOut {
    pub fn new(output: Box<dyn Output>, options: WriteOptions) -> Self {
        Self { out: ZipWriter::new(output), options, batch: Vec::new(), batch_bytes: 0 }
    }

    /// Compresse la fournée en parallèle, puis recopie les résultats dans l'ordre.
    fn flush_batch(&mut self) -> Result<()> {
        let batch = std::mem::take(&mut self.batch);
        self.batch_bytes = 0;
        for packed in compress_all(&batch, &self.options)? {
            let mut one = ZipArchive::new(Cursor::new(packed)).map_err(zip_error)?;
            let file = one.by_index_raw(0).map_err(zip_error)?;
            self.out.raw_copy_file(file).map_err(zip_error)?;
        }
        Ok(())
    }
}

fn compress_all(batch: &[(Meta, Vec<u8>)], options: &WriteOptions) -> Result<Vec<Vec<u8>>> {
    let pack = |(meta, data): &(Meta, Vec<u8>)| -> Result<Vec<u8>> {
        let mut writer = ZipWriter::new(Cursor::new(Vec::with_capacity(data.len() / 2 + 512)));
        put(&mut writer, meta, &mut data.as_slice(), options)?;
        Ok(writer.finish().map_err(zip_error)?.into_inner())
    };
    #[cfg(feature = "native")]
    {
        use rayon::prelude::*;
        if options.worker_count() > 1 {
            return batch.par_iter().map(pack).collect();
        }
    }
    batch.iter().map(pack).collect()
}

fn file_options<'k>(meta: &Meta, options: &'k WriteOptions) -> Result<FileOptions<'k, 'static, ExtendedFileOptions>> {
    let mut o: FileOptions<'k, 'static, ExtendedFileOptions> = FileOptions::default();
    // Un flux XZ vide déroute 7-Zip, et compresser zéro octet ne rapporte rien.
    let store = options.level == 0 || meta.size == Some(0) || already_compressed(&meta.path);
    let level = i64::from(options.level.clamp(1, 9));
    let (method, level) = match options.zip_method {
        _ if store => (CompressionMethod::Stored, None),
        ZipMethod::Deflate => (CompressionMethod::Deflated, Some(level)),
        #[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
        ZipMethod::Zstd => {
            return Err(crate::Error::UnsupportedFeature("ZIP en Zstandard dans un navigateur".into()));
        }
        #[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
        ZipMethod::Zstd => (CompressionMethod::Zstd, Some(i64::from(crate::codec::zstd_level(options.level)))),
        ZipMethod::Bzip2 => (CompressionMethod::Bzip2, Some(level)),
        ZipMethod::Xz => (CompressionMethod::Xz, Some(level)),
    };
    o = o
        .compression_method(method)
        .compression_level(level)
        .large_file(meta.size.is_none_or(|s| s >= ZIP64_FROM))
        .last_modified_time(DateTime::DEFAULT);
    if let Some(((y, mo, d), (h, mi, s))) = dos_time(meta.modified)
        && let Ok(date) = DateTime::from_date_and_time(y, mo, d, h, mi, s)
    {
        o = o.last_modified_time(date);
    }
    if let Some(mode) = meta.mode {
        o = o.unix_permissions(mode & 0o777);
    }
    if let Some(seconds) = meta.modified.and_then(|s| u32::try_from(s).ok()) {
        o.add_extra_field(0x5455, timestamp_field(seconds), false).map_err(zip_error)?;
    }
    if let Some(password) = &options.password {
        o = o.with_aes_encryption(AesMode::Aes256, password);
    }
    Ok(o)
}

/// Champ « extended timestamp » : la date de modification en UTC, à la seconde.
fn timestamp_field(seconds: u32) -> Vec<u8> {
    let mut field = vec![1];
    field.extend(seconds.to_le_bytes());
    field
}

fn put<W: Write + io::Seek>(
    writer: &mut ZipWriter<W>,
    meta: &Meta,
    data: &mut dyn Read,
    options: &WriteOptions,
) -> Result<()> {
    writer.start_file(&meta.path, file_options(meta, options)?).map_err(zip_error)?;
    io::copy(data, writer)?;
    Ok(())
}

impl ArchiveWriter for ZipOut {
    fn directory(&mut self, meta: &Meta) -> Result<()> {
        self.flush_batch()?;
        let options = WriteOptions { password: None, level: 0, ..self.options.clone() };
        let file_options = file_options(meta, &options)?;
        self.out.add_directory(&meta.path, file_options).map_err(zip_error)
    }

    fn file(&mut self, meta: &Meta, data: &mut dyn Read) -> Result<()> {
        if !meta.size.is_some_and(|s| s <= SMALL_FILE) {
            self.flush_batch()?;
            return put(&mut self.out, meta, data, &self.options);
        }
        let mut content = Vec::new();
        data.take(SMALL_FILE).read_to_end(&mut content)?;
        // Le fichier a grossi pendant la lecture : on bascule au fil de l'eau.
        let mut rest = [0_u8; 1];
        if content.len() as u64 == SMALL_FILE && data.read(&mut rest)? > 0 {
            self.flush_batch()?;
            let unsized_meta = Meta { size: None, ..meta.clone() };
            let mut whole = content.as_slice().chain(rest.as_slice()).chain(data);
            return put(&mut self.out, &unsized_meta, &mut whole, &self.options);
        }
        self.batch_bytes += content.len() as u64;
        self.batch.push((meta.clone(), content));
        if self.batch_bytes >= BATCH || self.batch.len() >= 1024 {
            self.flush_batch()?;
        }
        Ok(())
    }

    fn symlink(&mut self, meta: &Meta, target: &str) -> Result<()> {
        if self.options.password.is_some() {
            return Err(Error::UnsupportedFeature("lien symbolique dans un ZIP chiffré".into()));
        }
        self.flush_batch()?;
        let options = file_options(meta, &self.options)?;
        self.out.add_symlink(&meta.path, target, options).map_err(zip_error)
    }

    fn finish(mut self: Box<Self>) -> Result<()> {
        self.flush_batch()?;
        self.out.finish().map_err(zip_error)?.flush()?;
        Ok(())
    }
}
