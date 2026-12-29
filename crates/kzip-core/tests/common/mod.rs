//! Outils partagés par les tests. Les archives hostiles sont fabriquées octet par
//! octet : les bibliothèques refuseraient, à raison, de les écrire.
#![allow(dead_code)]

use kzip_core::inputs::{CreateOptions, CreateReport};
use kzip_core::{Archive, Control, Guard, Limits, Source};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use unicode_normalization::UnicodeNormalization;

pub fn guard(limits: Limits, archive: &Archive) -> Guard {
    Guard::new(limits, Control::default(), archive.source().len())
}

pub fn open(path: &Path) -> Archive {
    Archive::open(Source::from_path(path).unwrap()).unwrap()
}

pub fn open_bytes(name: &str, data: Vec<u8>) -> Archive {
    Archive::open(Source::from_bytes(name, data)).unwrap()
}

/// Octets difficiles à compresser, identiques à chaque exécution.
pub fn noise(len: usize, seed: u64) -> Vec<u8> {
    let mut state = seed | 1;
    (0..len)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state >> 24) as u8
        })
        .collect()
}

/// Un petit dossier varié : accents, vide, texte, binaire, sous-dossiers.
pub fn sample(root: &Path) -> PathBuf {
    let base = root.join("Dossier été");
    fs::create_dir_all(base.join("sous/vide")).unwrap();
    fs::write(base.join("lisez-moi.txt"), "Bonjour K. Zip\n".repeat(400)).unwrap();
    fs::write(base.join("vide.bin"), b"").unwrap();
    fs::write(base.join("sous/données.bin"), noise(300_000, 7)).unwrap();
    fs::write(base.join("sous/日本.csv"), "a;b\n1;2\n").unwrap();
    base
}

/// Contenu d'un dossier : chemin relatif vers octets, `None` pour un dossier.
pub fn snapshot(root: &Path) -> BTreeMap<String, Option<Vec<u8>>> {
    walkdir::WalkDir::new(root)
        .min_depth(1)
        .into_iter()
        .map(|e| e.unwrap())
        .map(|e| {
            let name = e.path().strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/");
            // Sur Mac, d'autres outils décomposent les accents (« e » puis « ´ ») : même nom.
            let name = name.nfc().collect::<String>();
            (name, e.file_type().is_file().then(|| fs::read(e.path()).unwrap()))
        })
        .collect()
}

pub fn pack(input: &Path, archive: &Path, options: &CreateOptions) -> CreateReport {
    kzip_core::inputs::create(&[input.to_path_buf()], archive, options, &Control::default()).unwrap()
}

/// Entrée ZIP « stockée », avec tout ce qu'un attaquant peut régler.
pub struct RawEntry<'a> {
    pub name: &'a [u8],
    pub data: &'a [u8],
    pub unix_mode: u32,
}

pub fn raw_zip(entries: &[RawEntry]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    for e in entries {
        let offset = out.len() as u32;
        let mut common = Vec::new();
        common.extend(20_u16.to_le_bytes());
        common.extend(0x0800_u16.to_le_bytes());
        common.extend([0; 6]);
        common.extend(crc32(e.data).to_le_bytes());
        common.extend((e.data.len() as u32).to_le_bytes());
        common.extend((e.data.len() as u32).to_le_bytes());
        common.extend((e.name.len() as u16).to_le_bytes());
        common.extend(0_u16.to_le_bytes());
        out.extend(b"PK\x03\x04");
        out.extend(&common);
        out.extend(e.name);
        out.extend(e.data);
        central.extend(b"PK\x01\x02");
        central.extend(0x031E_u16.to_le_bytes());
        central.extend(&common);
        central.extend([0; 6]);
        central.extend((e.unix_mode << 16).to_le_bytes());
        central.extend(offset.to_le_bytes());
        central.extend(e.name);
    }
    let start = out.len() as u32;
    out.extend(&central);
    out.extend(b"PK\x05\x06\0\0\0\0");
    out.extend((entries.len() as u16).to_le_bytes());
    out.extend((entries.len() as u16).to_le_bytes());
    out.extend((central.len() as u32).to_le_bytes());
    out.extend(start.to_le_bytes());
    out.extend(0_u16.to_le_bytes());
    out
}

pub fn file<'a>(name: &'a str, data: &'a [u8]) -> RawEntry<'a> {
    RawEntry { name: name.as_bytes(), data, unix_mode: 0o100_644 }
}

pub fn link<'a>(name: &'a str, target: &'a str) -> RawEntry<'a> {
    RawEntry { name: name.as_bytes(), data: target.as_bytes(), unix_mode: 0o120_777 }
}

pub fn crc32(data: &[u8]) -> u32 {
    !data.iter().fold(!0_u32, |crc, byte| {
        (0..8).fold(crc ^ u32::from(*byte), |c, _| (c >> 1) ^ (0xEDB8_8320 & (0_u32.wrapping_sub(c & 1))))
    })
}

/// En-tête TAR écrit à la main : `tar` refuserait un chemin avec `..`.
pub fn raw_tar(entries: &[(&str, u8, &str, &[u8])]) -> Vec<u8> {
    let mut out = Vec::new();
    for (name, kind, target, data) in entries {
        let mut h = [0_u8; 512];
        h[..name.len()].copy_from_slice(name.as_bytes());
        h[100..107].copy_from_slice(b"0000644");
        h[108..115].copy_from_slice(b"0000000");
        h[116..123].copy_from_slice(b"0000000");
        h[124..135].copy_from_slice(format!("{:011o}", data.len()).as_bytes());
        h[136..147].copy_from_slice(b"14000000000");
        h[156] = *kind;
        h[157..157 + target.len()].copy_from_slice(target.as_bytes());
        h[257..263].copy_from_slice(b"ustar\0");
        h[263..265].copy_from_slice(b"00");
        h[148..156].fill(b' ');
        let sum: u32 = h.iter().map(|b| u32::from(*b)).sum();
        h[148..155].copy_from_slice(format!("{sum:06o}\0").as_bytes());
        out.extend(h);
        out.extend(*data);
        out.resize(out.len().next_multiple_of(512), 0);
    }
    out.extend([0; 1024]);
    out
}
