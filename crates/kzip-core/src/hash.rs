//! Empreintes de fichiers.

use crate::{Control, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256, Sha512};
use std::fmt::Write as _;
use std::io::Read;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Algorithm {
    Sha256,
    Sha512,
    Blake3,
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::with_capacity(bytes.len() * 2), |mut out, b| {
        let _ = write!(out, "{b:02x}");
        out
    })
}

fn feed(reader: &mut dyn Read, control: &Control, mut update: impl FnMut(&[u8])) -> Result<()> {
    let mut buffer = vec![0_u8; 256 * 1024];
    loop {
        control.check()?;
        let n = reader.read(&mut buffer)?;
        if n == 0 {
            return Ok(());
        }
        update(&buffer[..n]);
    }
}

pub fn digest(reader: &mut dyn Read, algorithm: Algorithm, control: &Control) -> Result<String> {
    Ok(match algorithm {
        Algorithm::Sha256 => {
            let mut h = Sha256::new();
            feed(reader, control, |b| h.update(b))?;
            hex(&h.finalize())
        }
        Algorithm::Sha512 => {
            let mut h = Sha512::new();
            feed(reader, control, |b| h.update(b))?;
            hex(&h.finalize())
        }
        Algorithm::Blake3 => {
            let mut h = blake3::Hasher::new();
            feed(reader, control, |b| {
                h.update(b);
            })?;
            h.finalize().to_hex().to_string()
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vecteurs_connus() {
        let of = |a| digest(&mut &b"abc"[..], a, &Control::default()).unwrap();
        assert_eq!(of(Algorithm::Sha256), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert!(of(Algorithm::Sha512).starts_with("ddaf35a193617abacc417349ae204131"));
        assert_eq!(of(Algorithm::Blake3), "6437b3ac38465133ffb63b75273a8db548c558465d79db03fd359c6cd5bd9d85");
    }
}
