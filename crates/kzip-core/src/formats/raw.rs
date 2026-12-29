use super::{Adapter, ReadCtx, Sink};
use crate::{Entry, EntryKind, Error, Result, codec};
use std::io::Read;

/// Fichier seul compressé : `rapport.txt.gz`, `sauvegarde.sql.zst`…
pub struct Raw;

/// Contenu décompressé de la source, compté par le garde-fou.
pub(crate) fn content_reader<'a>(ctx: &ReadCtx<'a>) -> Result<Box<dyn Read + 'a>> {
    let raw = ctx.source.open()?;
    let inner: Box<dyn Read> = match ctx.format.codec {
        Some(codec) => codec::decoder(codec, Box::new(raw), ctx.guard.limits())?,
        None => Box::new(std::io::BufReader::new(raw)),
    };
    // Le flux entier n'est pas un fichier : on ne compte que le total et le rapport.
    Ok(Box::new(ctx.guard.wrap_stream(inner)))
}

fn describe(ctx: &ReadCtx) -> Entry {
    let name = ctx.source.name();
    let stripped = ctx.format.codec.and_then(|c| {
        let suffix = format!(".{}", c.extension());
        let cut = name.len().checked_sub(suffix.len())?;
        (cut > 0 && name.is_char_boundary(cut) && name[cut..].eq_ignore_ascii_case(&suffix))
            .then(|| name[..cut].to_owned())
    });
    Entry {
        compressed_size: Some(ctx.source.len()),
        method: ctx.format.codec.map(|c| c.extension().to_uppercase()),
        ..Entry::new(0, stripped.unwrap_or_else(|| format!("{name}.contenu")), EntryKind::File)
    }
}

impl Adapter for Raw {
    fn list(&self, ctx: &ReadCtx) -> Result<Vec<Entry>> {
        Ok(vec![describe(ctx)])
    }

    fn read(
        &self,
        ctx: &ReadCtx,
        wanted: &dyn Fn(&Entry) -> bool,
        sink: &mut dyn Sink,
    ) -> Result<()> {
        if ctx.format.codec.is_none() {
            return Err(Error::UnsupportedFormat(ctx.source.name().to_owned()));
        }
        let entry = describe(ctx);
        if wanted(&entry) {
            sink.entry(&entry, &mut content_reader(ctx)?)?;
        }
        Ok(())
    }
}
