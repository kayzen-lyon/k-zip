//! Couche de sécurité de K. Zip.
//!
//! Elle réunit trois contrôles : la structure de l'archive (`kzip-core`), le contenu
//! de chaque fichier ([`content`]) et les antivirus branchés sur le trait [`Scanner`].
//!
//! Le résultat n'est jamais une garantie : « aucune menace connue » ne veut pas dire
//! « sans danger ». Voir docs/SECURITY.md.

mod analysis;
mod content;
mod scanner;

#[cfg(feature = "native")]
mod clamd;
#[cfg(all(feature = "native", windows))]
mod amsi;
#[cfg(feature = "native")]
mod inspector;

pub use analysis::{Options, Report, analyze};
#[cfg(feature = "native")]
pub use clamd::Clamd;
#[cfg(all(feature = "native", windows))]
pub use amsi::Amsi;
#[cfg(feature = "native")]
pub use inspector::ScanBeforeWrite;
pub use scanner::{Outcome, Scanner, ScannerInfo, Verdict};

/// Antivirus utilisables sur cette machine, sans rien installer ni configurer.
///
/// Sous Windows, l'interface AMSI transmet au produit actif : Kayzen Security,
/// Microsoft Defender ou un autre. Ailleurs, un service ClamAV local s'il répond.
#[cfg(feature = "native")]
pub fn system_scanners() -> Vec<Box<dyn Scanner>> {
    let mut found: Vec<Box<dyn Scanner>> = Vec::new();
    #[cfg(windows)]
    if let Some(amsi) = Amsi::new() {
        found.push(Box::new(amsi));
    }
    if let Some(clamd) = Clamd::detect() {
        found.push(Box::new(clamd));
    }
    found
}
