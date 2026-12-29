//! Recherche de fichiers identiques. K. Zip les montre, il ne supprime rien.

use crate::hash::{self, Algorithm};
use crate::{Control, Result};
use serde::Serialize;
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use walkdir::WalkDir;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DuplicateGroup {
    pub size: u64,
    pub files: Vec<PathBuf>,
}

impl DuplicateGroup {
    pub fn wasted(&self) -> u64 {
        self.size * (self.files.len() as u64).saturating_sub(1)
    }
}

/// Compare d'abord les tailles, puis seulement les contenus de même taille.
pub fn find(roots: &[PathBuf], control: &Control) -> Result<Vec<DuplicateGroup>> {
    let mut by_size: HashMap<u64, Vec<PathBuf>> = HashMap::new();
    for item in roots.iter().flat_map(|r| WalkDir::new(r).into_iter().flatten()) {
        control.check()?;
        if !item.file_type().is_file() {
            continue;
        }
        let Ok(meta) = item.metadata() else { continue };
        if meta.len() > 0 {
            by_size.entry(meta.len()).or_default().push(item.into_path());
        }
    }
    let mut groups = Vec::new();
    for (size, files) in by_size.into_iter().filter(|(_, f)| f.len() > 1) {
        let mut by_hash: HashMap<String, Vec<PathBuf>> = HashMap::new();
        for file in files {
            // Un fichier verrouillé par un autre programme est simplement ignoré.
            let Ok(mut reader) = fs::File::open(&file) else { continue };
            let digest = hash::digest(&mut reader, Algorithm::Blake3, control)?;
            by_hash.entry(digest).or_default().push(file);
        }
        groups.extend(by_hash.into_values().filter(|f| f.len() > 1).map(|mut files| {
            files.sort();
            DuplicateGroup { size, files }
        }));
    }
    groups.sort_by(|a, b| b.wasted().cmp(&a.wasted()).then_with(|| a.files.cmp(&b.files)));
    Ok(groups)
}
