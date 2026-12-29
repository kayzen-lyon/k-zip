use serde::{Deserialize, Serialize};

/// Conclusion montrée à l'utilisateur. Six états, et aucun ne promet l'absence de danger.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    /// Aucune menace connue trouvée, par un antivirus qui a bien répondu.
    Clean,
    Suspicious,
    Malicious,
    /// Contenu chiffré : personne n'a pu le lire.
    Encrypted,
    /// Structure contrôlée, mais aucun antivirus n'a répondu.
    Unavailable,
    Error,
}

impl Verdict {
    pub fn label(self) -> &'static str {
        match self {
            Self::Clean => "Sain",
            Self::Suspicious => "Suspect",
            Self::Malicious => "Malveillant",
            Self::Encrypted => "Chiffré, non analysable",
            Self::Unavailable => "Analyse indisponible",
            Self::Error => "Erreur d'analyse",
        }
    }

    pub fn is_threat(self) -> bool {
        matches!(self, Self::Suspicious | Self::Malicious)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    NothingFound,
    /// Nom de la menace, tel que l'antivirus le donne.
    Threat(String),
    /// L'antivirus n'a pas répondu ou a refusé. Ce n'est jamais « sain ».
    Unavailable(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScannerInfo {
    pub id: String,
    pub name: String,
}

/// Un antivirus. C'est le seul point à écrire pour brancher un moteur, y compris
/// un moteur propriétaire tenu hors de ce dépôt.
pub trait Scanner: Send + Sync {
    fn info(&self) -> ScannerInfo;

    fn scan(&self, name: &str, data: &[u8]) -> Outcome;

    /// Taille au-delà de laquelle ce moteur refuse un fichier.
    fn max_bytes(&self) -> u64 {
        128 * 1024 * 1024
    }
}
