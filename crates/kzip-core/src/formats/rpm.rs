use super::cpio::walk_cpio;
use super::{Flow, ReadCtx, Walk};
use crate::{Codec, Entry, Error, Result, codec};
use std::io::{Chain, Cursor, Read};

/// Paquet RPM : deux blocs d'en-têtes, puis un CPIO compressé.
pub struct Rpm;

const LEAD: u64 = 96;
/// Aucun paquet réel n'a d'en-tête plus gros.
const MAX_HEADER: u64 = 256 * 1024 * 1024;

fn skip(input: &mut dyn Read, bytes: u64) -> Result<()> {
    let copied = std::io::copy(&mut input.take(bytes), &mut std::io::sink())?;
    if copied == bytes { Ok(()) } else { Err(Error::Corrupt("RPM tronqué".into())) }
}

/// Saute un bloc d'en-têtes et rend sa taille.
fn skip_header(input: &mut dyn Read) -> Result<u64> {
    let mut intro = [0_u8; 16];
    input.read_exact(&mut intro)?;
    if intro[..3] != [0x8E, 0xAD, 0xE8] {
        return Err(Error::Corrupt("en-tête RPM invalide".into()));
    }
    let word = |i: usize| u64::from(u32::from_be_bytes([intro[i], intro[i + 1], intro[i + 2], intro[i + 3]]));
    let size = word(8) * 16 + word(12);
    if size > MAX_HEADER {
        return Err(Error::Corrupt("en-tête RPM démesuré".into()));
    }
    skip(input, size)?;
    Ok(16 + size)
}

/// Le flux, dont on a déjà lu puis remis la signature.
type Payload<R> = Chain<Cursor<Vec<u8>>, R>;

fn payload<R: Read>(mut input: R) -> Result<(Option<Codec>, Payload<R>)> {
    let mut magic = vec![0_u8; 6];
    input.read_exact(&mut magic)?;
    let codec = match magic.as_slice() {
        [0x1F, 0x8B, ..] => Some(Codec::Gz),
        [b'B', b'Z', b'h', ..] => Some(Codec::Bz2),
        [0xFD, b'7', ..] => Some(Codec::Xz),
        [0x28, 0xB5, 0x2F, 0xFD, ..] => Some(Codec::Zst),
        [0x5D, 0, ..] => Some(Codec::Lzma),
        _ => None,
    };
    Ok((codec, Cursor::new(magic).chain(input)))
}

impl Walk for Rpm {
    fn walk(
        &self,
        ctx: &ReadCtx,
        visit: &mut dyn FnMut(Entry, &mut dyn Read) -> Result<Flow>,
    ) -> Result<()> {
        let mut input = std::io::BufReader::new(ctx.source.open()?);
        skip(&mut input, LEAD)?;
        let signature = skip_header(&mut input)?;
        skip(&mut input, (8 - signature % 8) % 8)?;
        skip_header(&mut input)?;
        let (codec, data) = payload(input)?;
        let content: Box<dyn Read> = match codec {
            Some(codec) => codec::decoder(codec, Box::new(data), ctx.guard.limits())?,
            None => Box::new(data),
        };
        walk_cpio(Box::new(ctx.guard.wrap_stream(content)), visit)
    }
}
