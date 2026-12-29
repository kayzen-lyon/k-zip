use std::io;

pub type Result<T, E = Error> = std::result::Result<T, E>;

/// Plafond qui a arrêté l'opération.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LimitKind {
    TotalSize,
    FileSize,
    FileCount,
    Ratio,
    Nesting,
    Memory,
    Duration,
    DiskSpace,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("erreur de lecture ou d'écriture : {0}")]
    Io(#[source] io::Error),
    #[error("format non reconnu : {0}")]
    UnsupportedFormat(String),
    #[error("fonction non prise en charge : {0}")]
    UnsupportedFeature(String),
    #[error("archive abîmée : {0}")]
    Corrupt(String),
    #[error("cette archive demande un mot de passe")]
    PasswordRequired,
    #[error("mot de passe incorrect")]
    BadPassword,
    #[error("plafond de sécurité atteint ({kind:?}, maximum {max})")]
    Limit { kind: LimitKind, max: u64 },
    #[error("chemin refusé dans l'archive : {0}")]
    UnsafePath(String),
    #[error("opération annulée")]
    Cancelled,
    #[error("ce fichier existe déjà : {0}")]
    AlreadyExists(String),
    #[error("{count} élément(s) seraient perdus, dont « {first} » : l'archive n'a pas été modifiée")]
    WouldLose { count: usize, first: String },
    #[error("demande invalide : {0}")]
    Invalid(String),
}

impl Error {
    /// Code stable, destiné aux programmes et à la traduction.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Io(_) => "io",
            Self::UnsupportedFormat(_) => "unsupported_format",
            Self::UnsupportedFeature(_) => "unsupported_feature",
            Self::Corrupt(_) => "corrupt",
            Self::PasswordRequired => "password_required",
            Self::BadPassword => "bad_password",
            Self::Limit { .. } => "limit",
            Self::UnsafePath(_) => "unsafe_path",
            Self::Cancelled => "cancelled",
            Self::AlreadyExists(_) => "already_exists",
            Self::WouldLose { .. } => "would_lose",
            Self::Invalid(_) => "invalid",
        }
    }

    /// Vrai si toute l'opération doit s'arrêter, et pas seulement l'entrée en cours.
    pub fn is_fatal(&self) -> bool {
        matches!(
            self,
            Self::Limit { .. } | Self::Cancelled | Self::PasswordRequired | Self::BadPassword
        )
    }

    fn duplicate(&self) -> Option<Self> {
        Some(match self {
            Self::Limit { kind, max } => Self::Limit { kind: *kind, max: *max },
            Self::Cancelled => Self::Cancelled,
            Self::PasswordRequired => Self::PasswordRequired,
            Self::BadPassword => Self::BadPassword,
            Self::Corrupt(m) => Self::Corrupt(m.clone()),
            Self::UnsupportedFeature(m) => Self::UnsupportedFeature(m.clone()),
            _ => return None,
        })
    }

    /// Retrouve une erreur K. Zip cachée au fond d'une chaîne d'erreurs.
    ///
    /// Nos plafonds sont levés à l'intérieur d'un `Read` : ils traversent les
    /// bibliothèques de formats, qui les emballent dans leurs propres types.
    pub fn find_in(error: &(dyn std::error::Error + 'static)) -> Option<Self> {
        let mut current = Some(error);
        for _ in 0..16 {
            let err = current?;
            if let Some(ours) = err.downcast_ref::<Self>()
                && let Some(copy) = ours.duplicate()
            {
                return Some(copy);
            }
            if let Some(io) = err.downcast_ref::<io::Error>()
                && let Some(inner) = io.get_ref()
            {
                current = Some(inner);
                continue;
            }
            current = err.source();
        }
        None
    }

    pub(crate) fn corrupt(message: impl std::fmt::Display) -> Self {
        Self::Corrupt(message.to_string())
    }
}

impl From<io::Error> for Error {
    fn from(error: io::Error) -> Self {
        if let Some(ours) = Self::find_in(&error) {
            return ours;
        }
        match error.kind() {
            io::ErrorKind::UnexpectedEof => Self::Corrupt("fin de fichier inattendue".into()),
            io::ErrorKind::InvalidData | io::ErrorKind::InvalidInput => {
                Self::Corrupt(error.to_string())
            }
            _ => Self::Io(error),
        }
    }
}

impl From<Error> for io::Error {
    fn from(error: Error) -> Self {
        match error {
            Error::Io(inner) => inner,
            other => io::Error::other(other),
        }
    }
}
