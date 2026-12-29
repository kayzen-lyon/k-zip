//! Compression d'un flux unique : gzip, bzip2, xz, zstd, lz4, brotli.

use crate::{Codec, Error, Limits, Result, zst};
use std::io::{self, Read, Write};

/// Taille des tampons d'entrée des décodeurs.
const BUFFER: usize = 128 * 1024;

pub fn decoder<'a>(
    codec: Codec,
    input: Box<dyn Read + 'a>,
    limits: &Limits,
) -> Result<Box<dyn Read + 'a>> {
    let memory_kib = u32::try_from(limits.max_memory_bytes / 1024).unwrap_or(u32::MAX);
    let input = io::BufReader::with_capacity(BUFFER, input);
    Ok(match codec {
        Codec::Gz => Box::new(flate2::bufread::MultiGzDecoder::new(input)),
        Codec::Bz2 => Box::new(bzip2::bufread::MultiBzDecoder::new(input)),
        Codec::Xz => Box::new(lzma_rust2::XzReader::new_mem_limit(input, true, memory_kib)),
        Codec::Lzma => Box::new(lzma_rust2::LzmaReader::new_mem_limit(input, memory_kib, None)?),
        Codec::Zst => zst::decoder(input, limits.max_memory_bytes)?,
        Codec::Lz4 => Box::new(lz4_flex::frame::FrameDecoder::new(input)),
        Codec::Br => Box::new(brotli::Decompressor::new(input, BUFFER)),
    })
}

/// Un encodeur qu'il faut clore explicitement pour écrire sa fin de flux.
pub trait Encoder: Write {
    fn finish(self: Box<Self>) -> io::Result<()>;
}

pub(crate) struct Closing<E, F>(pub(crate) E, pub(crate) F);

impl<E: Write, F> Write for Closing<E, F> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.write(buf)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

impl<E: Write, F: FnOnce(E) -> io::Result<()>> Encoder for Closing<E, F> {
    fn finish(self: Box<Self>) -> io::Result<()> {
        (self.1)(self.0)
    }
}

/// `level` va de 0 (rapide) à 9 (le plus petit).
pub fn encoder<'a>(
    codec: Codec,
    output: Box<dyn Write + Send + 'a>,
    level: u8,
    threads: u32,
) -> Result<Box<dyn Encoder + 'a>> {
    let level = level.min(9);
    Ok(match codec {
        Codec::Gz => Box::new(Closing(
            flate2::write::GzEncoder::new(output, flate2::Compression::new(u32::from(level))),
            |e: flate2::write::GzEncoder<_>| e.finish().map(drop),
        )),
        Codec::Bz2 => Box::new(Closing(
            bzip2::write::BzEncoder::new(output, bzip2::Compression::new(u32::from(level.max(1)))),
            |e: bzip2::write::BzEncoder<_>| e.finish().map(drop),
        )),
        Codec::Xz => xz_encoder(output, level, threads)?,
        Codec::Zst => zst::encoder(output, level)?,
        Codec::Lz4 => Box::new(Closing(
            lz4_flex::frame::FrameEncoder::new(output),
            |e: lz4_flex::frame::FrameEncoder<_>| e.finish().map(drop).map_err(io::Error::other),
        )),
        Codec::Br => Box::new(Closing(
            brotli::CompressorWriter::new(output, BUFFER, u32::from(level.max(1)), 22),
            |mut e: brotli::CompressorWriter<_>| {
                e.flush()?;
                drop(e.into_inner());
                Ok(())
            },
        )),
        Codec::Lzma => {
            return Err(Error::UnsupportedFeature("création de fichiers .lzma".into()));
        }
    })
}

fn xz_encoder<'a>(
    output: Box<dyn Write + Send + 'a>,
    level: u8,
    threads: u32,
) -> Result<Box<dyn Encoder + 'a>> {
    let mut options = lzma_rust2::XzOptions::with_preset(u32::from(level));
    if threads <= 1 {
        return Ok(Box::new(Closing(
            lzma_rust2::XzWriter::new(output, options)?,
            |e: lzma_rust2::XzWriter<_>| e.finish().map(drop),
        )));
    }
    let block = u64::from(options.lzma_options.dict_size).max(1 << 20) * 3;
    options.set_block_size(std::num::NonZeroU64::new(block));
    Ok(Box::new(Closing(
        lzma_rust2::XzWriterMt::new(output, options, threads)?,
        |e: lzma_rust2::XzWriterMt<_>| e.finish().map(drop),
    )))
}

#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
pub(crate) fn zstd_level(level: u8) -> i32 {
    [1, 2, 3, 5, 7, 9, 12, 15, 18, 19][usize::from(level.min(9))]
}
