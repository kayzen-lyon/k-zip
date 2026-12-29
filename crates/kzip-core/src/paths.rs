//! Nettoyage des chemins fournis par une archive.
//!
//! Règle : un chemin qui tente de remonter (`..`) est refusé. Une racine absolue est
//! retirée. Un nom que le système ne sait pas porter est corrigé. Tout est signalé.

use serde::{Deserialize, Serialize};
use unicode_normalization::UnicodeNormalization;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PathIssue {
    /// Remonte hors du dossier : refusé.
    Traversal,
    /// Chemin absolu, lettre de lecteur ou partage réseau : racine retirée.
    Absolute,
    /// Nom réservé de Windows (`CON`, `NUL`…).
    ReservedName,
    /// Caractère interdit, flux NTFS caché (`:`), point ou espace final.
    InvalidCharacter,
    /// Caractère qui inverse l'affichage et peut masquer la vraie extension.
    BidiControl,
    ControlCharacter,
    TooLong,
    Empty,
}

impl PathIssue {
    pub fn is_blocking(self) -> bool {
        matches!(self, Self::Traversal | Self::TooLong | Self::Empty)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CleanPath {
    pub components: Vec<String>,
    pub issues: Vec<PathIssue>,
}

impl CleanPath {
    pub fn blocked(&self) -> Option<PathIssue> {
        self.issues.iter().copied().find(|i| i.is_blocking())
    }

    pub fn display(&self) -> String {
        self.components.join("/")
    }

    /// Clé de comparaison : deux noms qui se confondent sous Windows ou macOS
    /// donnent la même clé.
    pub fn collision_key(&self) -> String {
        collision_key(&self.display())
    }
}

pub fn collision_key(path: &str) -> String {
    path.nfc().flat_map(char::to_lowercase).collect()
}

const MAX_COMPONENT_BYTES: usize = 255;
const MAX_DEPTH: usize = 128;

pub fn is_bidi_control(c: char) -> bool {
    matches!(c, '\u{200E}' | '\u{200F}' | '\u{061C}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
}

fn is_reserved(component: &str) -> bool {
    let stem = component.split('.').next().unwrap_or("").trim_end().to_ascii_uppercase();
    match stem.as_str() {
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$" | "CLOCK$" => true,
        _ => {
            let digit = stem.strip_prefix("COM").or_else(|| stem.strip_prefix("LPT"));
            digit.is_some_and(|d| {
                matches!(d, "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³")
            })
        }
    }
}

/// Retire `C:`, `\\serveur\partage`, `\\?\` et les barres initiales.
fn strip_root(path: &str) -> (&str, bool) {
    let trimmed = path.trim_start_matches(['/', '\\']);
    let mut absolute = trimmed.len() != path.len();
    let mut rest = trimmed;
    if let Some(after) = rest.strip_prefix("?\\").or_else(|| rest.strip_prefix(".\\")).filter(|_| absolute) {
        rest = after;
    }
    let bytes = rest.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        absolute = true;
        rest = rest[2..].trim_start_matches(['/', '\\']);
    }
    (rest, absolute)
}

/// Nettoie un chemin. `windows` applique en plus les règles de noms de Windows.
pub fn clean(raw: &str, windows: bool) -> CleanPath {
    let mut issues = Vec::new();
    let mut note = |issue: PathIssue| {
        if !issues.contains(&issue) {
            issues.push(issue);
        }
    };
    let (rest, absolute) = strip_root(raw);
    if absolute {
        note(PathIssue::Absolute);
    }
    let mut components = Vec::new();
    // « \ » est toujours un séparateur : trop d'outils Windows en écrivent dans les ZIP.
    for part in rest.split(['/', '\\']) {
        if part.is_empty() || part == "." {
            continue;
        }
        if part.trim_end_matches([' ', '.']).is_empty() && part.starts_with("..") {
            note(PathIssue::Traversal);
            continue;
        }
        let part = clean_component(part, windows, &mut note);
        if part.len() > MAX_COMPONENT_BYTES {
            note(PathIssue::TooLong);
        }
        components.push(part);
    }
    if components.len() > MAX_DEPTH {
        note(PathIssue::TooLong);
    }
    if components.is_empty() {
        note(PathIssue::Empty);
    }
    CleanPath { components, issues }
}

fn clean_component(part: &str, windows: bool, note: &mut dyn FnMut(PathIssue)) -> String {
    let mut out = String::with_capacity(part.len());
    for c in part.chars() {
        if is_bidi_control(c) {
            note(PathIssue::BidiControl);
            out.push('_');
        } else if c.is_control() {
            note(PathIssue::ControlCharacter);
            out.push('_');
        } else if windows && matches!(c, '<' | '>' | ':' | '"' | '|' | '?' | '*') {
            note(PathIssue::InvalidCharacter);
            out.push('_');
        } else {
            out.push(c);
        }
    }
    if !windows {
        return out;
    }
    let kept = out.trim_end_matches([' ', '.']).len();
    if kept < out.len() {
        note(PathIssue::InvalidCharacter);
        let tail = out.len() - kept;
        out.truncate(kept);
        out.extend(std::iter::repeat_n('_', tail));
    }
    if is_reserved(&out) {
        note(PathIssue::ReservedName);
        out.insert(0, '_');
    }
    out
}

/// Vrai si un lien placé en `link` et visant `target` reste dans le dossier.
///
/// La cible ne peut remonter qu'au début (`../../x`), jamais après un nom : à travers
/// un autre lien, `a/..` ne désigne pas forcément le dossier de départ.
pub fn link_stays_inside(link: &CleanPath, target: &str) -> bool {
    let (_, absolute) = strip_root(target);
    if absolute || target.is_empty() || target.contains(['\0', ':']) {
        return false;
    }
    let mut depth = link.components.len().saturating_sub(1);
    let mut named = false;
    for part in target.split(['/', '\\']) {
        match part {
            "" | "." => {}
            ".." if named || depth == 0 => return false,
            ".." => depth -= 1,
            _ => named = true,
        }
    }
    named
}

#[cfg(test)]
mod tests {
    use super::*;

    fn win(raw: &str) -> CleanPath {
        clean(raw, true)
    }

    #[test]
    fn remontees_refusees() {
        for raw in ["../x", "a/../../x", "a\\..\\..\\x", "..", ".. /x", "a/.../../x", "/../etc/passwd"] {
            assert_eq!(win(raw).blocked(), Some(PathIssue::Traversal), "{raw}");
        }
    }

    #[test]
    fn racines_retirees() {
        for (raw, expected) in [
            ("/etc/passwd", "etc/passwd"),
            ("C:\\Windows\\x.dll", "Windows/x.dll"),
            ("C:x.dll", "x.dll"),
            ("\\\\serveur\\partage\\x", "serveur/partage/x"),
            ("\\\\?\\C:\\x", "x"),
        ] {
            let path = win(raw);
            assert_eq!(path.display(), expected, "{raw}");
            assert!(path.issues.contains(&PathIssue::Absolute), "{raw}");
        }
    }

    #[test]
    fn noms_windows() {
        assert_eq!(win("NUL.txt").display(), "_NUL.txt");
        assert_eq!(win("a/com1").display(), "a/_com1");
        assert_eq!(win("facture.pdf:cache.exe").display(), "facture.pdf_cache.exe");
        assert_eq!(win("fin. ").display(), "fin__");
        assert_eq!(win("COMPTE.txt").display(), "COMPTE.txt");
    }

    #[test]
    fn inversion_d_affichage() {
        let path = win("facture\u{202E}fdp.exe");
        assert!(path.issues.contains(&PathIssue::BidiControl));
        assert_eq!(path.display(), "facture_fdp.exe");
    }

    #[test]
    fn liens() {
        let link = clean("a/b/lien", false);
        assert!(link_stays_inside(&link, "../c"));
        assert!(link_stays_inside(&link, "../../c"));
        for target in ["../../../c", "/etc", "x/../../../..", "x/../y", "C:\\x", "", "..", "."] {
            assert!(!link_stays_inside(&link, target), "{target}");
        }
    }

    #[test]
    fn collisions_de_casse_et_d_accents() {
        assert_eq!(collision_key("Été.TXT"), collision_key("e\u{301}te\u{301}.txt"));
    }
}
