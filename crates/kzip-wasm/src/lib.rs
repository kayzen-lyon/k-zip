//! Le moteur K. Zip dans une page web : tout se passe dans l'appareil, rien n'est envoyé.
//!
//! Les résultats structurés passent en JSON ; les erreurs sont des objets
//! `{ code, message }`, avec les mêmes codes que partout ailleurs.

use kzip_core::create::{self, ArchiveWriter, MemoryOutput, Meta, WriteOptions};
use kzip_core::formats::{CAPABILITIES, Flow, Sink};
use kzip_core::hash::{self, Algorithm};
use kzip_core::{Archive, Control, Entry, EntryKind, Error, Failure, Guard, Limits, Source, inspect, paths};
use kzip_security::{Options, analyze};
use serde::Serialize;
use std::collections::HashSet;
use std::io::Read;
use wasm_bindgen::prelude::*;

const GIB: u64 = 1024 * 1024 * 1024;

/// Un onglet dispose de 4 Go au mieux : les plafonds sont serrés en conséquence.
fn limits() -> Limits {
    Limits {
        max_total_bytes: 2 * GIB,
        max_entry_bytes: GIB,
        max_entries: 100_000,
        max_memory_bytes: GIB / 2,
        ..Limits::default()
    }
}

fn fail(error: &Error) -> JsValue {
    let body = serde_json::json!({ "code": error.code(), "message": error.to_string() });
    JsValue::from_str(&body.to_string())
}

fn json<T: Serialize>(value: &T) -> Result<String, JsValue> {
    serde_json::to_string(value).map_err(|e| fail(&Error::Invalid(e.to_string())))
}

fn options(text: &str) -> Result<WriteOptions, JsValue> {
    let options: WriteOptions =
        serde_json::from_str(text).map_err(|e| fail(&Error::Invalid(e.to_string())))?;
    // Pas de fils d'exécution dans une page.
    Ok(WriteOptions { threads: 1, ..options })
}

#[wasm_bindgen]
pub fn formats() -> Result<String, JsValue> {
    json(&CAPABILITIES)
}

/// Format déduit d'un nom de fichier, en JSON, ou rien s'il ne se crée pas.
#[wasm_bindgen(js_name = formatFromName)]
pub fn format_from_name(name: &str) -> Option<String> {
    create::format_from_name(name).and_then(|f| serde_json::to_string(&f).ok())
}

#[wasm_bindgen]
pub fn digest(mut data: &[u8], algorithm: &str) -> Result<String, JsValue> {
    let algorithm = match algorithm {
        "sha256" => Algorithm::Sha256,
        "sha512" => Algorithm::Sha512,
        "blake3" => Algorithm::Blake3,
        other => return Err(fail(&Error::Invalid(format!("empreinte inconnue : {other}")))),
    };
    hash::digest(&mut data, algorithm, &Control::default()).map_err(|e| fail(&e))
}

#[wasm_bindgen]
pub struct OpenArchive(Archive);

#[wasm_bindgen]
impl OpenArchive {
    #[wasm_bindgen(constructor)]
    pub fn new(name: String, data: Vec<u8>) -> Result<OpenArchive, JsValue> {
        Archive::open(Source::from_bytes(name, data)).map(Self).map_err(|e| fail(&e))
    }

    fn guard(&self) -> Guard {
        Guard::new(limits(), Control::default(), self.0.source().len())
    }

    pub fn inspect(&self, password: Option<String>) -> Result<String, JsValue> {
        let found = inspect::inspect(&self.0, password.as_deref(), &self.guard()).map_err(|e| fail(&e))?;
        json(&found)
    }

    /// Structure, contenu et archives imbriquées. Sans antivirus, le verdict au mieux
    /// est « analyse indisponible » : une page web ne peut pas en interroger un.
    pub fn scan(&self, password: Option<String>) -> Result<String, JsValue> {
        json(&analyze(&self.0, &Options { password, limits: limits(), scanners: &[] }, &Control::default()))
    }

    pub fn test(&self, password: Option<String>) -> Result<String, JsValue> {
        let report = self.0.test(password.as_deref(), &self.guard()).map_err(|e| fail(&e))?;
        json(&report)
    }

    pub fn read(&self, index: usize, password: Option<String>) -> Result<Vec<u8>, JsValue> {
        self.0
            .read_entry(index, password.as_deref(), &self.guard(), GIB)
            .map_err(|e| fail(&e))
    }

    /// Extrait en un seul passage : `each(chemin, octets, secondes)` par fichier, avec
    /// des chemins déjà nettoyés. `indices` vide : tout. Rend les échecs en JSON.
    #[wasm_bindgen(js_name = extractEach)]
    pub fn extract_each(
        &self,
        indices: &[u32],
        password: Option<String>,
        each: &js_sys::Function,
    ) -> Result<String, JsValue> {
        let mut sink = Each { call: each, used: HashSet::new(), failures: Vec::new() };
        let wanted = |e: &Entry| {
            e.is_file() && (indices.is_empty() || indices.iter().any(|i| *i as usize == e.index))
        };
        self.0.read(password.as_deref(), &self.guard(), &wanted, &mut sink).map_err(|e| fail(&e))?;
        json(&sink.failures)
    }

    /// Réécrit l'archive dans un autre format, chemins nettoyés, liens écartés.
    pub fn convert(&self, options_json: &str, password: Option<String>) -> Result<Vec<u8>, JsValue> {
        let output = MemoryOutput::default();
        let writer = create::writer(Box::new(output.clone()), &options(options_json)?).map_err(|e| fail(&e))?;
        let mut copy = Copy(writer);
        self.0.read(password.as_deref(), &self.guard(), &|_| true, &mut copy).map_err(|e| fail(&e))?;
        copy.0.finish().map_err(|e| fail(&e))?;
        Ok(output.into_bytes())
    }
}

struct Each<'a> {
    call: &'a js_sys::Function,
    used: HashSet<String>,
    failures: Vec<Failure>,
}

impl Each<'_> {
    /// Un doublon devient « nom (2).ext », comme sur ordinateur.
    fn free_name(&mut self, path: &str) -> String {
        let (stem, extension) = match path.rsplit_once('.') {
            Some((s, e)) if !e.contains('/') && !s.is_empty() => (s, format!(".{e}")),
            _ => (path, String::new()),
        };
        let candidates = std::iter::once(path.to_owned())
            .chain((2..).map(|n| format!("{stem} ({n}){extension}")));
        for name in candidates {
            if self.used.insert(paths::collision_key(&name)) {
                return name;
            }
        }
        path.to_owned()
    }
}

impl Sink for Each<'_> {
    fn entry(&mut self, entry: &Entry, data: &mut dyn Read) -> kzip_core::Result<Flow> {
        let clean = paths::clean(&entry.path, true);
        if clean.blocked().is_some() {
            return self.failed(entry, Error::UnsafePath(entry.path.clone()));
        }
        let mut content = Vec::new();
        if let Err(error) = data.read_to_end(&mut content) {
            return self.failed(entry, error.into());
        }
        let path = JsValue::from_str(&self.free_name(&clean.display()));
        let bytes = js_sys::Uint8Array::from(content.as_slice());
        let modified = entry.modified.map_or(JsValue::NULL, |m| JsValue::from_f64(m as f64));
        self.call
            .call3(&JsValue::NULL, &path, &bytes, &modified)
            .map_err(|_| Error::Cancelled)?;
        Ok(Flow::Continue)
    }

    fn failed(&mut self, entry: &Entry, error: Error) -> kzip_core::Result<Flow> {
        if error.is_fatal() {
            return Err(error);
        }
        self.failures.push(Failure::new(&entry.path, &error));
        Ok(Flow::Continue)
    }
}

struct Copy(Box<dyn ArchiveWriter>);

impl Sink for Copy {
    fn entry(&mut self, entry: &Entry, data: &mut dyn Read) -> kzip_core::Result<Flow> {
        let clean = paths::clean(&entry.path, true);
        if clean.blocked().is_some() {
            return Ok(Flow::Continue);
        }
        let meta = Meta { path: clean.display(), size: entry.size, modified: entry.modified, mode: entry.mode };
        match entry.kind {
            EntryKind::File => self.0.file(&meta, data)?,
            EntryKind::Directory => self.0.directory(&meta)?,
            _ => {}
        }
        Ok(Flow::Continue)
    }
}

#[wasm_bindgen]
pub struct ArchiveBuilder {
    writer: Box<dyn ArchiveWriter>,
    output: MemoryOutput,
}

#[wasm_bindgen]
impl ArchiveBuilder {
    #[wasm_bindgen(constructor)]
    pub fn new(options_json: &str) -> Result<ArchiveBuilder, JsValue> {
        let output = MemoryOutput::default();
        let writer = create::writer(Box::new(output.clone()), &options(options_json)?).map_err(|e| fail(&e))?;
        Ok(Self { writer, output })
    }

    /// `modified` : secondes depuis 1970.
    pub fn add(&mut self, path: &str, mut data: &[u8], modified: Option<f64>) -> Result<(), JsValue> {
        let clean = paths::clean(path, false);
        if clean.blocked().is_some() {
            return Err(fail(&Error::UnsafePath(path.to_owned())));
        }
        let meta = Meta {
            path: clean.display(),
            size: Some(data.len() as u64),
            modified: modified.map(|m| m as i64),
            mode: None,
        };
        self.writer.file(&meta, &mut data).map_err(|e| fail(&e))
    }

    pub fn finish(self) -> Result<Vec<u8>, JsValue> {
        self.writer.finish().map_err(|e| fail(&e))?;
        Ok(self.output.into_bytes())
    }
}
