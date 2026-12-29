//! Un fichier par format. Aucun adaptateur n'écrit sur le disque.

mod ar;
mod cab;
mod cpio;
mod iso;
mod lha;
mod rar;
mod raw;
mod rpm;
mod sevenz;
mod tar;
mod zip;

use crate::{Container, Entry, Error, Format, Guard, Result, Source};
use serde::Serialize;
use std::io::Read;

pub(crate) use self::raw::content_reader;
pub(crate) use self::zip::map_err as zip_error;

pub struct ReadCtx<'a> {
    pub source: &'a Source,
    pub format: Format,
    pub password: Option<&'a str>,
    pub guard: &'a Guard,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flow {
    Continue,
    Stop,
}

/// Destination des entrées lues.
pub trait Sink {
    /// Reçoit une entrée et son contenu. Le lecteur est vide pour un dossier ou un lien.
    fn entry(&mut self, entry: &Entry, data: &mut dyn Read) -> Result<Flow>;

    /// Entrée impossible à ouvrir. Par défaut, l'erreur arrête tout.
    fn failed(&mut self, _entry: &Entry, error: Error) -> Result<Flow> {
        Err(error)
    }
}

/// Structure inhabituelle, sans être forcément hostile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Quirk {
    /// Des entrées partagent les mêmes octets : signature des bombes sans récursion.
    OverlappingEntries,
    /// En-têtes locaux et répertoire central en désaccord.
    InconsistentHeaders,
    /// Plusieurs entrées portent exactement le même nom : deux logiciels peuvent
    /// donc montrer deux contenus différents.
    HiddenDuplicates,
    /// Des données précèdent l'archive (auto-extractible, fichier polyglotte).
    PrefixData,
}

pub trait Adapter: Send + Sync {
    fn list(&self, ctx: &ReadCtx) -> Result<Vec<Entry>>;

    fn read(
        &self,
        ctx: &ReadCtx,
        wanted: &dyn Fn(&Entry) -> bool,
        sink: &mut dyn Sink,
    ) -> Result<()>;

    fn quirks(&self, _source: &Source) -> Result<Vec<Quirk>> {
        Ok(Vec::new())
    }
}

pub fn adapter(format: Format) -> Box<dyn Adapter> {
    match format.container {
        Container::Zip => Box::new(zip::Zip),
        Container::SevenZ => Box::new(sevenz::SevenZ),
        Container::Rar => Box::new(rar::Rar),
        Container::Tar => Box::new(tar::Tar),
        Container::Cab => Box::new(cab::Cab),
        Container::Iso => Box::new(iso::Iso),
        Container::Ar => Box::new(ar::Ar),
        Container::Cpio => Box::new(cpio::Cpio),
        Container::Rpm => Box::new(rpm::Rpm),
        Container::Lha => Box::new(lha::Lha),
        Container::Raw => Box::new(raw::Raw),
    }
}

/// Parcours commun aux formats séquentiels : la même fonction liste et lit.
pub(crate) trait Walk {
    /// Appelle `visit` pour chaque entrée, avec de quoi lire son contenu.
    fn walk(
        &self,
        ctx: &ReadCtx,
        visit: &mut dyn FnMut(Entry, &mut dyn Read) -> Result<Flow>,
    ) -> Result<()>;
}

impl<T: Walk + Send + Sync> Adapter for T {
    fn list(&self, ctx: &ReadCtx) -> Result<Vec<Entry>> {
        let mut entries = Vec::new();
        self.walk(ctx, &mut |entry, _| {
            ctx.guard.count_entry()?;
            entries.push(entry);
            Ok(Flow::Continue)
        })?;
        Ok(entries)
    }

    fn read(
        &self,
        ctx: &ReadCtx,
        wanted: &dyn Fn(&Entry) -> bool,
        sink: &mut dyn Sink,
    ) -> Result<()> {
        self.walk(ctx, &mut |entry, data| {
            ctx.guard.count_entry()?;
            if !wanted(&entry) {
                return Ok(Flow::Continue);
            }
            sink.entry(&entry, data)
        })
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Capability {
    pub id: &'static str,
    pub label: &'static str,
    pub extensions: &'static [&'static str],
    pub read: bool,
    pub create: bool,
    pub edit: bool,
    pub decrypt: bool,
    pub encrypt: bool,
    pub volumes: bool,
    pub note: Option<&'static str>,
}

const fn cap(
    id: &'static str,
    label: &'static str,
    extensions: &'static [&'static str],
    flags: [bool; 6],
    note: Option<&'static str>,
) -> Capability {
    let [read, create, edit, decrypt, encrypt, volumes] = flags;
    Capability { id, label, extensions, read, create, edit, decrypt, encrypt, volumes, note }
}

const Y: bool = true;
const N: bool = false;

/// État exact de chaque format. C'est la seule source de vérité : la ligne de
/// commande, l'API, l'application et le site lisent ce tableau.
pub const CAPABILITIES: &[Capability] = &[
    cap("zip", "ZIP", &["zip", "zipx", "jar", "apk", "epub", "cbz"], [Y, Y, Y, Y, Y, Y],
        Some("Chiffrement AES-256 à la création. L'ancien ZipCrypto est lu, jamais écrit.")),
    cap("7z", "7Z", &["7z", "cb7"], [Y, Y, Y, Y, Y, Y],
        Some("AES-256, noms de fichiers chiffrés en option.")),
    cap("rar", "RAR", &["rar", "cbr"], [Y, N, N, Y, N, Y],
        Some("Lecture seule : la licence du format réserve sa création à WinRAR.")),
    cap("tar", "TAR", &["tar"], [Y, Y, Y, N, N, Y], None),
    cap("tar.gz", "TAR.GZ", &["tar.gz", "tgz"], [Y, Y, Y, N, N, Y], None),
    cap("tar.bz2", "TAR.BZ2", &["tar.bz2", "tbz2"], [Y, Y, Y, N, N, Y], None),
    cap("tar.xz", "TAR.XZ", &["tar.xz", "txz"], [Y, Y, Y, N, N, Y], None),
    cap("tar.zst", "TAR.ZST", &["tar.zst", "tzst"], [Y, Y, Y, N, N, Y], None),
    cap("tar.lz4", "TAR.LZ4", &["tar.lz4"], [Y, Y, Y, N, N, Y], None),
    cap("tar.br", "TAR.BR", &["tar.br", "tbr"], [Y, Y, Y, N, N, Y], None),
    cap("gz", "GZ", &["gz"], [Y, Y, N, N, N, Y], Some("Un seul fichier.")),
    cap("bz2", "BZ2", &["bz2"], [Y, Y, N, N, N, Y], Some("Un seul fichier.")),
    cap("xz", "XZ", &["xz"], [Y, Y, N, N, N, Y], Some("Un seul fichier.")),
    cap("zst", "ZST", &["zst"], [Y, Y, N, N, N, Y], Some("Un seul fichier.")),
    cap("lz4", "LZ4", &["lz4"], [Y, Y, N, N, N, Y], Some("Un seul fichier.")),
    cap("br", "BR", &["br"], [Y, Y, N, N, N, Y], Some("Un seul fichier.")),
    cap("lzma", "LZMA", &["lzma"], [Y, N, N, N, N, N], Some("Un seul fichier.")),
    cap("cab", "CAB", &["cab"], [Y, N, N, N, N, N], None),
    cap("iso", "ISO", &["iso"], [Y, N, N, N, N, N], Some("ISO 9660, Joliet et Rock Ridge.")),
    cap("ar", "AR / DEB", &["deb", "ar", "a"], [Y, N, N, N, N, N], None),
    cap("rpm", "RPM", &["rpm"], [Y, N, N, N, N, N], None),
    cap("cpio", "CPIO", &["cpio"], [Y, N, N, N, N, N], Some("Variante « newc ».")),
    cap("lha", "LHA / LZH", &["lzh", "lha"], [Y, N, N, N, N, N], None),
];
