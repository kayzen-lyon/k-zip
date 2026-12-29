//! Zstandard. La version complète partout ; dans un navigateur, où elle ne se compile
//! pas, `ruzstd` décode au fil de l'eau et compresse à un seul niveau.

pub(crate) use imp::{decoder, encoder};

#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod imp {
    use crate::codec::{Closing, Encoder, zstd_level};
    use std::io::{self, BufRead, Read, Write};

    pub(crate) fn decoder<'a>(input: impl BufRead + 'a, max_memory: u64) -> io::Result<Box<dyn Read + 'a>> {
        let mut decoder = zstd::Decoder::with_buffer(input)?;
        // Fenêtre maximale : au-delà, l'archive demanderait trop de mémoire.
        decoder.window_log_max(max_memory.max(1 << 20).ilog2().min(31))?;
        Ok(Box::new(decoder))
    }

    pub(crate) fn encoder<'a>(output: Box<dyn Write + Send + 'a>, level: u8) -> io::Result<Box<dyn Encoder + 'a>> {
        Ok(Box::new(Closing(
            zstd::Encoder::new(output, zstd_level(level))?,
            |e: zstd::Encoder<'_, _>| e.finish().map(drop),
        )))
    }
}

#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
mod imp {
    use crate::codec::{Closing, Encoder};
    use ruzstd::decoding::{FrameDecoder, StreamingDecoder};
    use ruzstd::encoding::{CompressionLevel, compress_to_vec};
    use std::io::{self, BufRead, Read, Write};

    /// Un fichier `.zst` peut aligner plusieurs trames : `ruzstd` n'en lit qu'une.
    struct Frames<R: Read> {
        current: Option<StreamingDecoder<R, FrameDecoder>>,
        max_window: usize,
    }

    impl<R: BufRead> Read for Frames<R> {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            while let Some(decoder) = &mut self.current {
                let n = decoder.read(buf)?;
                if n > 0 || buf.is_empty() {
                    return Ok(n);
                }
                let Some(done) = self.current.take() else { break };
                let mut rest = done.into_inner();
                if !rest.fill_buf()?.is_empty() {
                    self.current = Some(open(rest, self.max_window)?);
                }
            }
            Ok(0)
        }
    }

    fn open<R: Read>(input: R, max: usize) -> io::Result<StreamingDecoder<R, FrameDecoder>> {
        StreamingDecoder::new_with_max_window_size(input, max as _)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))
    }

    pub(crate) fn decoder<'a>(input: impl BufRead + 'a, max_memory: u64) -> io::Result<Box<dyn Read + 'a>> {
        let max_window = usize::try_from(max_memory).unwrap_or(usize::MAX);
        Ok(Box::new(Frames { current: Some(open(input, max_window)?), max_window }))
    }

    struct Pending<'a> {
        output: Box<dyn Write + Send + 'a>,
        data: Vec<u8>,
    }

    impl Write for Pending<'_> {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.data.extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    pub(crate) fn encoder<'a>(output: Box<dyn Write + Send + 'a>, _level: u8) -> io::Result<Box<dyn Encoder + 'a>> {
        Ok(Box::new(Closing(Pending { output, data: Vec::new() }, |mut p: Pending<'_>| {
            p.output.write_all(&compress_to_vec(p.data.as_slice(), CompressionLevel::Fastest))
        })))
    }
}
