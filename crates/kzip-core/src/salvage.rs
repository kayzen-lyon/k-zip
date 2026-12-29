//! Sauvetage d'un ZIP abîmé : table des matières perdue, fichier tronqué…
//!
//! On relit chaque en-tête local et on ne garde que les fichiers dont la somme de
//! contrôle est juste. Rien n'est inventé ni « réparé » au hasard.

use crate::create::{ArchiveWriter, Meta, Output, WriteOptions, writer};
use crate::detect::find;
use crate::{Error, Guard, Result, Source, paths};
use serde::Serialize;
use std::collections::HashSet;
use std::io::{Read, Seek, SeekFrom};
use zip::read::read_zipfile_from_stream;

const LOCAL_HEADER: &[u8] = b"PK\x03\x04";
const WINDOW: usize = 1024 * 1024;
/// Un fichier récupéré tient en mémoire le temps d'être vérifié.
const MAX_FILE: u64 = 1024 * 1024 * 1024;

#[derive(Debug, Default, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SalvageReport {
    pub recovered: Vec<String>,
    pub lost: Vec<String>,
}

/// Positions de tous les en-têtes locaux.
fn headers(source: &Source, guard: &Guard) -> Result<Vec<u64>> {
    let mut reader = source.open()?;
    let mut found = Vec::new();
    let mut window: Vec<u8> = Vec::new();
    let mut start = 0_u64;
    loop {
        guard.check()?;
        let keep = window.len().min(LOCAL_HEADER.len() - 1);
        start += (window.len() - keep) as u64;
        window.drain(..window.len() - keep);
        if (&mut reader).take(WINDOW as u64).read_to_end(&mut window)? == 0 {
            return Ok(found);
        }
        let mut from = 0;
        while let Some(at) = find(&window[from..], LOCAL_HEADER) {
            found.push(start + (from + at) as u64);
            from += at + LOCAL_HEADER.len();
        }
    }
}

pub fn salvage_zip(source: &Source, output: Box<dyn Output>, guard: &Guard) -> Result<SalvageReport> {
    let mut out = writer(output, &WriteOptions::default())?;
    let mut report = SalvageReport::default();
    let mut names = HashSet::new();
    let mut covered = 0;
    for offset in headers(source, guard)? {
        // Un en-tête au milieu d'un fichier déjà récupéré appartient à un ZIP imbriqué.
        if offset < covered {
            continue;
        }
        guard.count_entry()?;
        if let Some(end) = recover(source, offset, guard, out.as_mut(), &mut names, &mut report)? {
            covered = end;
        }
    }
    out.finish()?;
    if report.recovered.is_empty() {
        return Err(Error::Corrupt("aucun fichier intact n'a pu être récupéré".into()));
    }
    Ok(report)
}

fn recover(
    source: &Source,
    offset: u64,
    guard: &Guard,
    out: &mut dyn ArchiveWriter,
    names: &mut HashSet<String>,
    report: &mut SalvageReport,
) -> Result<Option<u64>> {
    let mut reader = source.open()?;
    reader.seek(SeekFrom::Start(offset))?;
    let (path, content) = {
        let Ok(Some(file)) = read_zipfile_from_stream(&mut reader) else {
            report.lost.push(format!("fichier illisible, à l'octet {offset}"));
            return Ok(None);
        };
        let raw = file.name().map(std::borrow::Cow::into_owned).unwrap_or_default();
        let clean = paths::clean(&raw, false);
        if file.is_dir() || clean.blocked().is_some() {
            return Ok(None);
        }
        let mut content = Vec::new();
        let read = guard.wrap(file).take(MAX_FILE + 1).read_to_end(&mut content);
        (clean.display(), read.map(|_| content))
    };
    match content {
        // Coupé au plafond, donc jamais vérifié : surtout ne pas le dire intact.
        Ok(content) if content.len() as u64 > MAX_FILE => {
            report.lost.push(format!("{path} (plus de 1 Go)"));
            Ok(None)
        }
        Ok(content) if names.insert(path.clone()) => {
            let meta = Meta { path: path.clone(), size: Some(content.len() as u64), ..Meta::default() };
            out.file(&meta, &mut content.as_slice())?;
            report.recovered.push(path);
            Ok(Some(reader.stream_position()?))
        }
        Ok(_) => {
            report.lost.push(format!("{path} (doublon)"));
            Ok(None)
        }
        Err(error) => {
            let error = guard.explain(error.into());
            if error.is_fatal() {
                return Err(error);
            }
            report.lost.push(path);
            Ok(None)
        }
    }
}
