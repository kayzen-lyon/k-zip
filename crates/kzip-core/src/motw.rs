//! « Marque du Web » : l'étiquette que Windows pose sur un fichier venu d'Internet.
//!
//! La recopier sur chaque fichier extrait garde actifs SmartScreen et le mode protégé
//! d'Office. Beaucoup d'archiveurs l'oublient, et les pirates le savent.

use std::path::Path;

/// Contenu de l'étiquette de l'archive, s'il y en a une.
#[cfg(windows)]
pub fn read(archive: &Path) -> Option<Vec<u8>> {
    let data = std::fs::read(stream(archive)).ok()?;
    (!data.is_empty() && data.len() < 8192).then_some(data)
}

#[cfg(windows)]
pub fn write(file: &Path, mark: &[u8]) -> std::io::Result<()> {
    std::fs::write(stream(file), mark)
}

#[cfg(windows)]
fn stream(path: &Path) -> std::path::PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(":Zone.Identifier");
    name.into()
}

#[cfg(not(windows))]
pub fn read(_archive: &Path) -> Option<Vec<u8>> {
    None
}

#[cfg(not(windows))]
pub fn write(_file: &Path, _mark: &[u8]) -> std::io::Result<()> {
    Ok(())
}
