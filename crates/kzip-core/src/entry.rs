use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EntryKind {
    File,
    Directory,
    Symlink,
    Hardlink,
    /// Périphérique, tube nommé… : jamais extrait.
    Special,
}

/// Une entrée telle que l'archive la décrit. Rien ici n'est digne de confiance.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub index: usize,
    /// Chemin brut, séparateurs compris.
    pub path: String,
    pub kind: EntryKind,
    /// Taille annoncée. `None` si le format ne la donne pas.
    pub size: Option<u64>,
    pub compressed_size: Option<u64>,
    pub encrypted: bool,
    /// Secondes depuis 1970, UTC.
    pub modified: Option<i64>,
    pub mode: Option<u32>,
    pub link_target: Option<String>,
    pub method: Option<String>,
    pub crc32: Option<u32>,
}

impl Entry {
    pub fn new(index: usize, path: impl Into<String>, kind: EntryKind) -> Self {
        Self {
            index,
            path: path.into(),
            kind,
            size: None,
            compressed_size: None,
            encrypted: false,
            modified: None,
            mode: None,
            link_target: None,
            method: None,
            crc32: None,
        }
    }

    pub fn is_file(&self) -> bool {
        self.kind == EntryKind::File
    }

    pub fn is_dir(&self) -> bool {
        self.kind == EntryKind::Directory
    }

    pub(crate) fn kind_from_mode(mode: u32) -> EntryKind {
        match mode & 0o170_000 {
            0o040_000 => EntryKind::Directory,
            0o120_000 => EntryKind::Symlink,
            0 | 0o100_000 => EntryKind::File,
            _ => EntryKind::Special,
        }
    }
}
