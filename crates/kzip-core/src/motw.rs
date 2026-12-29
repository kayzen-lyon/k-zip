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

/// Équivalent macOS : la quarantaine, que lit Gatekeeper.
#[cfg(target_os = "macos")]
const QUARANTINE: &str = "com.apple.quarantine";

#[cfg(target_os = "macos")]
pub fn read(archive: &Path) -> Option<Vec<u8>> {
    xattr::get(archive, QUARANTINE).ok().flatten()
}

#[cfg(target_os = "macos")]
pub fn write(file: &Path, mark: &[u8]) -> std::io::Result<()> {
    xattr::set(file, QUARANTINE, mark)
}

/// Reporte l'étiquette d'une archive sur celle qui en est tirée. Un disque FAT ne la
/// connaît pas : ce n'est pas une erreur.
pub fn copy(from: &Path, to: &Path) {
    if let Some(mark) = read(from) {
        let _ = write(to, &mark);
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
pub fn read(_archive: &Path) -> Option<Vec<u8>> {
    None
}

#[cfg(not(any(windows, target_os = "macos")))]
pub fn write(_file: &Path, _mark: &[u8]) -> std::io::Result<()> {
    Ok(())
}
