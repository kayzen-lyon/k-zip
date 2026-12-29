//! Indices tirés du contenu d'un fichier. Ce ne sont pas des signatures de virus.

use kzip_core::inspect::{Finding, FindingCode, Severity, extension, is_executable_name};

/// Formats bâtis sur le ZIP : ce sont des documents, pas des « archives cachées ».
const ZIP_BASED: &[&str] = &[
    "docx", "docm", "dotx", "dotm", "xlsx", "xlsm", "xltx", "xltm", "xlsb", "pptx", "pptm", "ppsx",
    "ppsm", "odt", "ods", "odp", "odg", "epub", "jar", "apk", "xpi", "crx", "vsix", "nupkg", "3mf",
];
const ARCHIVES: &[&str] = &[
    "zip", "7z", "rar", "gz", "bz2", "xz", "zst", "tar", "cab", "lz4", "iso", "lzh", "cpio", "rpm", "deb",
];
/// Type d'un document récent dont les macros s'activent à l'ouverture.
const MACRO_PART: &[u8] = b"vbaProject.bin";
const OLE_MAGIC: &[u8] = &[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

/// Programme Windows, Linux ou macOS.
fn is_program(data: &[u8]) -> bool {
    let pe = data.starts_with(b"MZ") && data.len() > 0x40 && {
        let at = u32::from_le_bytes([data[0x3C], data[0x3D], data[0x3E], data[0x3F]]) as usize;
        data.get(at..at.saturating_add(4)) == Some(b"PE\0\0")
    };
    let mach_o = matches!(
        data.get(..4),
        Some([0xCF | 0xCE, 0xFA, 0xED, 0xFE] | [0xFE, 0xED, 0xFA, 0xCE | 0xCF])
    );
    pe || data.starts_with(b"\x7FELF") || mach_o
}

pub fn has_macros(data: &[u8]) -> bool {
    if data.starts_with(b"PK\x03\x04") {
        return contains(data, MACRO_PART);
    }
    data.starts_with(OLE_MAGIC) && {
        let name: Vec<u8> = "_VBA_PROJECT".encode_utf16().flat_map(u16::to_le_bytes).collect();
        contains(data, &name)
    }
}

/// Vrai si le contenu est une archive à ouvrir à son tour.
pub fn is_nested_archive(path: &str, data: &[u8]) -> bool {
    let ext = extension(path);
    !ZIP_BASED.contains(&ext.as_str())
        && (ARCHIVES.contains(&ext.as_str())
            || infer::get(data).is_some_and(|t| ARCHIVES.contains(&t.extension())))
}

pub fn findings(path: &str, data: &[u8]) -> Vec<Finding> {
    let mut found = Vec::new();
    // Une bibliothèque Unix (« libx.so.6 ») ou un binaire sans extension est normal.
    let ext = extension(path);
    let plain = !ext.is_empty() && !ext.bytes().all(|b| b.is_ascii_digit());
    let known = is_executable_name(path)
        || ["so", "dylib", "sys", "ocx", "node", "pyd", "drv", "mui", "efi", "ax", "bin", "o", "elf", "xll", "winmd", "acm", "tlb", "cpl", "wasm", "run", "appimage", "out"]
            .contains(&ext.as_str());
    if plain && !known && is_program(data) {
        found.push(
            Finding::at(FindingCode::TypeMismatch, Severity::Danger, path)
                .with("programme sous une autre extension"),
        );
    }
    if has_macros(data) {
        found.push(Finding::at(FindingCode::OfficeMacro, Severity::Warning, path));
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn program() -> Vec<u8> {
        let mut data = vec![0; 0x100];
        data[..2].copy_from_slice(b"MZ");
        data[0x3C] = 0x80;
        data[0x80..0x84].copy_from_slice(b"PE\0\0");
        data
    }

    #[test]
    fn programme_deguise() {
        assert_eq!(findings("facture.pdf", &program())[0].code, FindingCode::TypeMismatch);
        assert!(findings("outil.exe", &program()).is_empty());
        assert!(findings("texte.txt", b"MZ, deux lettres banales").is_empty());
        assert!(findings("libc.so.6", b"\x7FELF.....").is_empty());
    }

    #[test]
    fn macros() {
        let mut ole = OLE_MAGIC.to_vec();
        ole.extend("_VBA_PROJECT".encode_utf16().flat_map(u16::to_le_bytes));
        assert_eq!(findings("a.doc", &ole)[0].code, FindingCode::OfficeMacro);
        assert!(!has_macros(OLE_MAGIC));
    }

    #[test]
    fn un_document_n_est_pas_une_archive_cachee() {
        let zip = b"PK\x03\x04reste du fichier";
        assert!(!is_nested_archive("rapport.docx", zip));
        assert!(is_nested_archive("donnees.dat", zip));
        assert!(is_nested_archive("donnees.zip", zip));
    }
}
