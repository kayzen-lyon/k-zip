use std::time::Duration;

const MIB: u64 = 1024 * 1024;
const GIB: u64 = 1024 * MIB;

/// Plafonds appliqués à toute lecture d'archive.
///
/// Ils portent sur les octets **réellement produits**, jamais sur les tailles
/// annoncées par l'archive, qu'un fichier piégé peut falsifier.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Limits {
    /// Total décompressé.
    pub max_total_bytes: u64,
    /// Taille d'un seul fichier décompressé.
    pub max_entry_bytes: u64,
    /// Nombre d'entrées.
    pub max_entries: u64,
    /// Rapport entre taille produite et taille de l'archive.
    pub max_ratio: u64,
    /// Volume en dessous duquel le rapport n'est pas contrôlé : un petit fichier
    /// texte se compresse parfois mille fois sans aucun danger.
    pub ratio_floor_bytes: u64,
    /// Archives dans des archives, à l'analyse.
    pub max_nesting: u32,
    /// Mémoire accordée à un décodeur.
    pub max_memory_bytes: u64,
    /// Durée totale, en secondes. Zéro : pas de limite.
    pub max_seconds: u64,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_total_bytes: 200 * GIB,
            max_entry_bytes: 100 * GIB,
            max_entries: 1_000_000,
            max_ratio: 300,
            ratio_floor_bytes: 100 * MIB,
            max_nesting: 3,
            max_memory_bytes: 2 * GIB,
            max_seconds: 0,
        }
    }
}

impl Limits {
    /// Réglage serré : pièces jointes, service local, archives d'origine inconnue.
    pub fn strict() -> Self {
        Self {
            max_total_bytes: 2 * GIB,
            max_entry_bytes: GIB,
            max_entries: 50_000,
            max_ratio: 150,
            ratio_floor_bytes: 32 * MIB,
            max_nesting: 3,
            max_memory_bytes: 512 * MIB,
            max_seconds: 120,
        }
    }

    pub fn duration(&self) -> Option<Duration> {
        (self.max_seconds > 0).then(|| Duration::from_secs(self.max_seconds))
    }
}
