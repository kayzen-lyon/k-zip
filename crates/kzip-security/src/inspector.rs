use crate::content;
use crate::scanner::{Outcome, Scanner};
use kzip_core::Entry;
use kzip_core::extract::{ContentInspector, ContentVerdict};
use kzip_core::inspect::Severity;
use std::fs;
use std::io::Read;
use std::path::Path;

/// Contrôle chaque fichier pendant l'extraction, avant qu'il n'apparaisse.
///
/// Une menace connue ou un programme déguisé n'est jamais écrit. Un antivirus muet ne
/// bloque pas l'extraction : le rapport d'analyse le dit, l'utilisateur décide.
pub struct ScanBeforeWrite<'a> {
    pub scanners: &'a [Box<dyn Scanner>],
}

impl ContentInspector for ScanBeforeWrite<'_> {
    fn inspect(&self, entry: &Entry, file: &Path) -> ContentVerdict {
        let max = self.scanners.iter().map(|s| s.max_bytes()).max().unwrap_or(1 << 20);
        let mut data = Vec::new();
        let read = fs::File::open(file).and_then(|f| f.take(max + 1).read_to_end(&mut data));
        if let Err(error) = read {
            // L'antivirus du système a pu saisir le fichier avant nous.
            return ContentVerdict::Reject(format!("fichier illisible après écriture : {error}"));
        }
        let disguised = content::findings(&entry.path, &data)
            .into_iter()
            .find(|f| f.severity == Severity::Danger);
        if let Some(finding) = disguised {
            return ContentVerdict::Reject(finding.detail.unwrap_or_default());
        }
        for scanner in self.scanners.iter().filter(|s| data.len() as u64 <= s.max_bytes()) {
            if let Outcome::Threat(name) = scanner.scan(&entry.path, &data) {
                return ContentVerdict::Reject(name);
            }
        }
        ContentVerdict::Accept
    }
}
