//! Reconnaissance du format par le contenu. L'extension ne sert qu'aux rares
//! formats sans signature (Brotli, LZMA brut).

use crate::codec;
use crate::source::ReadSeek;
use crate::{Error, Limits, Result, Source};
use serde::{Deserialize, Serialize};
use std::io::{Read, Seek, SeekFrom};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Container {
    Zip,
    #[serde(rename = "7z")]
    SevenZ,
    Rar,
    Tar,
    Cab,
    Iso,
    Ar,
    Cpio,
    Rpm,
    Lha,
    /// Un seul fichier compressé, sans conteneur.
    Raw,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Codec {
    Gz,
    Bz2,
    Xz,
    Lzma,
    Zst,
    Lz4,
    Br,
}

impl Codec {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Gz => "gz",
            Self::Bz2 => "bz2",
            Self::Xz => "xz",
            Self::Lzma => "lzma",
            Self::Zst => "zst",
            Self::Lz4 => "lz4",
            Self::Br => "br",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Format {
    pub container: Container,
    pub codec: Option<Codec>,
}

impl Format {
    pub const fn plain(container: Container) -> Self {
        Self { container, codec: None }
    }

    pub const fn coded(container: Container, codec: Codec) -> Self {
        Self { container, codec: Some(codec) }
    }

    /// Nom court affiché : « ZIP », « TAR.GZ », « GZ »…
    pub fn label(&self) -> String {
        let base = match self.container {
            Container::Zip => "ZIP",
            Container::SevenZ => "7Z",
            Container::Rar => "RAR",
            Container::Tar => "TAR",
            Container::Cab => "CAB",
            Container::Iso => "ISO",
            Container::Ar => "AR",
            Container::Cpio => "CPIO",
            Container::Rpm => "RPM",
            Container::Lha => "LHA",
            Container::Raw => "",
        };
        match (base, self.codec) {
            ("", Some(c)) => c.extension().to_uppercase(),
            (b, Some(c)) => format!("{b}.{}", c.extension().to_uppercase()),
            (b, None) => b.to_owned(),
        }
    }
}

const SEVENZ: &[u8] = b"7z\xBC\xAF\x27\x1C";
const RAR: &[u8] = b"Rar!\x1A\x07";
/// Zone fouillée dans un exécutable auto-extractible.
const SFX_SCAN: usize = 4 * 1024 * 1024;

fn codec_from_magic(head: &[u8]) -> Option<Codec> {
    Some(match head {
        [0x1F, 0x8B, ..] => Codec::Gz,
        [b'B', b'Z', b'h', b'1'..=b'9', ..] => Codec::Bz2,
        [0xFD, b'7', b'z', b'X', b'Z', 0, ..] => Codec::Xz,
        [0x28, 0xB5, 0x2F, 0xFD, ..] | [0x50..=0x5F, 0x2A, 0x4D, 0x18, ..] => Codec::Zst,
        [0x04, 0x22, 0x4D, 0x18, ..] => Codec::Lz4,
        _ => return None,
    })
}

fn container_from_magic(head: &[u8]) -> Option<Container> {
    if head.starts_with(b"PK\x03\x04") || head.starts_with(b"PK\x05\x06") || head.starts_with(b"PK\x07\x08") {
        return Some(Container::Zip);
    }
    if head.starts_with(SEVENZ) {
        return Some(Container::SevenZ);
    }
    if head.starts_with(RAR) {
        return Some(Container::Rar);
    }
    if head.starts_with(b"MSCF") {
        return Some(Container::Cab);
    }
    if head.starts_with(b"!<arch>\n") {
        return Some(Container::Ar);
    }
    if head.starts_with(b"070701") || head.starts_with(b"070702") {
        return Some(Container::Cpio);
    }
    if head.starts_with(&[0xED, 0xAB, 0xEE, 0xDB]) {
        return Some(Container::Rpm);
    }
    if head.len() > 6 && head[2] == b'-' && head[6] == b'-' && matches!(&head[3..5], b"lh" | b"lz" | b"pm") {
        return Some(Container::Lha);
    }
    is_tar_header(head).then_some(Container::Tar)
}

/// Un en-tête TAR se reconnaît à sa somme de contrôle, même sans « ustar ».
pub(crate) fn is_tar_header(head: &[u8]) -> bool {
    let Some(block) = head.get(..512) else { return false };
    if block.iter().all(|b| *b == 0) {
        return false;
    }
    let field: String = block[148..156]
        .iter()
        .map(|b| char::from(*b))
        .filter(char::is_ascii_digit)
        .collect();
    let Ok(expected) = u32::from_str_radix(&field, 8) else { return false };
    let sum: u32 = block
        .iter()
        .enumerate()
        .map(|(i, b)| if (148..156).contains(&i) { 32 } else { u32::from(*b) })
        .sum();
    sum == expected
}

fn read_up_to(reader: &mut dyn Read, max: usize) -> std::io::Result<Vec<u8>> {
    let mut buf = Vec::with_capacity(max.min(64 * 1024));
    reader.take(max as u64).read_to_end(&mut buf)?;
    Ok(buf)
}

pub fn detect(source: &Source) -> Result<Format> {
    if source.is_empty() {
        return Err(Error::UnsupportedFormat("le fichier est vide".into()));
    }
    let mut reader = source.open()?;
    let head = read_up_to(&mut reader, 1024)?;

    if let Some(container) = container_from_magic(&head) {
        return Ok(Format::plain(container));
    }
    if let Some(codec) = codec_from_magic(&head).or_else(|| codec_from_name(source.name(), &head)) {
        return Ok(Format { container: inner_container(source, codec), codec: Some(codec) });
    }
    if is_iso(&mut reader)? {
        return Ok(Format::plain(Container::Iso));
    }
    if let Some(container) = embedded(&mut reader, &head)? {
        return Ok(Format::plain(container));
    }
    Err(Error::UnsupportedFormat(source.name().to_owned()))
}

fn codec_from_name(name: &str, head: &[u8]) -> Option<Codec> {
    let lower = name.to_lowercase();
    if lower.ends_with(".br") || lower.ends_with(".tbr") {
        return Some(Codec::Br);
    }
    let lzma_name = lower.ends_with(".lzma") || lower.ends_with(".tlz");
    (lzma_name && head.first().is_some_and(|b| *b < 225)).then_some(Codec::Lzma)
}

/// Regarde ce qui se cache sous la compression, sans dépasser un kilo-octet.
fn inner_container(source: &Source, codec: Codec) -> Container {
    let peek = || -> Result<Vec<u8>> {
        let mut decoder = codec::decoder(codec, Box::new(source.open()?), &Limits::strict())?;
        Ok(read_up_to(&mut decoder, 1024)?)
    };
    match peek().ok().and_then(|head| container_from_magic(&head)) {
        Some(c @ (Container::Tar | Container::Cpio)) => c,
        _ => Container::Raw,
    }
}

fn is_iso(reader: &mut Box<dyn ReadSeek>) -> Result<bool> {
    let mut magic = [0_u8; 5];
    reader.seek(SeekFrom::Start(0x8001))?;
    Ok(reader.read_exact(&mut magic).is_ok() && &magic == b"CD001")
}

/// Archive placée derrière autre chose : auto-extractible, image avec ZIP accolé…
fn embedded(reader: &mut Box<dyn ReadSeek>, head: &[u8]) -> Result<Option<Container>> {
    if head.starts_with(b"MZ") || head.starts_with(b"\x7FELF") {
        reader.seek(SeekFrom::Start(0))?;
        let scan = read_up_to(reader, SFX_SCAN)?;
        if find(&scan, RAR).is_some() {
            return Ok(Some(Container::Rar));
        }
        if find(&scan, SEVENZ).is_some() {
            return Ok(Some(Container::SevenZ));
        }
    }
    reader.seek(SeekFrom::Start(0))?;
    Ok(zip::ZipArchive::new(reader).ok().filter(|z| !z.is_empty()).map(|_| Container::Zip))
}

pub(crate) fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

/// Première position d'une signature 7z dans un auto-extractible.
pub(crate) fn sevenz_offset(reader: &mut dyn Read) -> std::io::Result<u64> {
    let scan = read_up_to(reader, SFX_SCAN)?;
    Ok(find(&scan, SEVENZ).unwrap_or(0) as u64)
}
