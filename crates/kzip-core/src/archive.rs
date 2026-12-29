use crate::formats::{self, Adapter, Flow, ReadCtx, Sink};
use crate::{Container, Entry, Error, Format, Guard, Result, Source};
use std::io::Read;

/// Une archive ouverte : son origine, son format et l'adaptateur qui sait la lire.
pub struct Archive {
    source: Source,
    format: Format,
    adapter: Box<dyn Adapter>,
}

/// Une bibliothèque de format qui panique sur un fichier piégé devient une erreur
/// ordinaire : l'appelant peut nettoyer, et la fenêtre ou le service reste debout.
fn contained<T>(run: impl FnOnce() -> Result<T>) -> Result<T> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(run))
        .unwrap_or_else(|_| Err(Error::Corrupt("structure incohérente".into())))
}

impl Archive {
    pub fn open(source: Source) -> Result<Self> {
        let format = crate::detect::detect(&source)?;
        Ok(Self { source, format, adapter: formats::adapter(format) })
    }

    pub fn format(&self) -> Format {
        self.format
    }

    pub fn source(&self) -> &Source {
        &self.source
    }

    fn ctx<'a>(&'a self, password: Option<&'a str>, guard: &'a Guard) -> ReadCtx<'a> {
        ReadCtx { source: &self.source, format: self.format, password, guard }
    }

    pub fn list(&self, password: Option<&str>, guard: &Guard) -> Result<Vec<Entry>> {
        contained(|| self.adapter.list(&self.ctx(password, guard))).map_err(|e| guard.explain(e))
    }

    /// Parcourt les entrées voulues dans l'ordre de l'archive.
    pub fn read(
        &self,
        password: Option<&str>,
        guard: &Guard,
        wanted: &dyn Fn(&Entry) -> bool,
        sink: &mut dyn Sink,
    ) -> Result<()> {
        contained(|| self.adapter.read(&self.ctx(password, guard), wanted, sink)).map_err(|e| guard.explain(e))
    }

    /// Particularités de structure utiles à l'analyse de sécurité.
    pub fn quirks(&self) -> Result<Vec<formats::Quirk>> {
        contained(|| self.adapter.quirks(&self.source))
    }

    /// Lit une seule entrée en mémoire, sans dépasser `max` octets.
    pub fn read_entry(
        &self,
        index: usize,
        password: Option<&str>,
        guard: &Guard,
        max: u64,
    ) -> Result<Vec<u8>> {
        struct One {
            max: u64,
            data: Option<Vec<u8>>,
        }
        impl Sink for One {
            fn entry(&mut self, _: &Entry, data: &mut dyn Read) -> Result<Flow> {
                let mut buf = Vec::new();
                data.take(self.max + 1).read_to_end(&mut buf)?;
                if buf.len() as u64 > self.max {
                    return Err(Error::Limit { kind: crate::LimitKind::Memory, max: self.max });
                }
                self.data = Some(buf);
                Ok(Flow::Stop)
            }
        }
        let mut one = One { max, data: None };
        self.read(password, guard, &|e| e.index == index, &mut one)?;
        one.data.ok_or_else(|| Error::Invalid(format!("entrée {index} introuvable")))
    }

    /// Relit tout et vérifie les sommes de contrôle, sans rien écrire.
    pub fn test(&self, password: Option<&str>, guard: &Guard) -> Result<TestReport> {
        let mut report = TestReport::default();
        self.read(password, guard, &|e| e.is_file(), &mut report)?;
        Ok(report)
    }

    pub fn can_encrypt_names(&self) -> bool {
        matches!(self.format.container, Container::SevenZ | Container::Rar)
    }
}

#[derive(Debug, Default, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TestReport {
    pub files: u64,
    pub bytes: u64,
    pub failures: Vec<Failure>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Failure {
    pub path: String,
    pub code: String,
    pub message: String,
}

impl Failure {
    pub fn new(path: &str, error: &Error) -> Self {
        Self { path: path.to_owned(), code: error.code().to_owned(), message: error.to_string() }
    }
}

impl Sink for TestReport {
    fn entry(&mut self, entry: &Entry, data: &mut dyn Read) -> Result<Flow> {
        match std::io::copy(data, &mut std::io::sink()) {
            Ok(n) => {
                self.files += 1;
                self.bytes += n;
                Ok(Flow::Continue)
            }
            Err(e) => self.failed(entry, e.into()),
        }
    }

    fn failed(&mut self, entry: &Entry, error: Error) -> Result<Flow> {
        if error.is_fatal() {
            return Err(error);
        }
        self.failures.push(Failure::new(&entry.path, &error));
        Ok(Flow::Continue)
    }
}
