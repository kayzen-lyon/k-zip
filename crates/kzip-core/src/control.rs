//! Annulation, progression et application des plafonds.

use crate::{Error, LimitKind, Limits, Result};
use std::io::{self, Read};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, Default)]
pub struct CancelToken(Arc<AtomicBool>);

impl CancelToken {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Listing,
    Extracting,
    Compressing,
    Verifying,
    Scanning,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub phase: Phase,
    pub current: String,
    pub done_bytes: u64,
    /// Zéro quand le total est inconnu.
    pub total_bytes: u64,
    pub done_files: u64,
}

type ProgressFn = Arc<dyn Fn(&Progress) + Send + Sync>;

/// Ce que l'appelant fournit : de quoi annuler, de quoi suivre.
#[derive(Clone, Default)]
pub struct Control {
    pub cancel: CancelToken,
    progress: Option<ProgressFn>,
}

impl Control {
    pub fn new(cancel: CancelToken) -> Self {
        Self { cancel, progress: None }
    }

    pub fn on_progress(self, f: impl Fn(&Progress) + Send + Sync + 'static) -> Self {
        Self { progress: Some(Arc::new(f)), ..self }
    }

    pub fn report(&self, progress: &Progress) {
        if let Some(f) = &self.progress {
            f(progress);
        }
    }

    pub fn check(&self) -> Result<()> {
        if self.cancel.is_cancelled() { Err(Error::Cancelled) } else { Ok(()) }
    }
}

#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
type Clock = std::time::Instant;

/// Compteur partagé par toute une opération de lecture.
///
/// Chaque lecteur d'entrée passe par lui : c'est ici, et nulle part ailleurs, que
/// les bombes de décompression sont arrêtées.
pub struct Guard {
    limits: Limits,
    control: Control,
    archive_bytes: u64,
    produced: AtomicU64,
    entries: AtomicU64,
    tripped: Mutex<Option<(LimitKind, u64)>>,
    #[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
    started: Clock,
}

impl Guard {
    pub fn new(limits: Limits, control: Control, archive_bytes: u64) -> Self {
        Self {
            limits,
            control,
            archive_bytes,
            produced: AtomicU64::new(0),
            entries: AtomicU64::new(0),
            tripped: Mutex::new(None),
            #[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
            started: Clock::now(),
        }
    }

    pub fn limits(&self) -> &Limits {
        &self.limits
    }

    pub fn control(&self) -> &Control {
        &self.control
    }

    pub fn produced(&self) -> u64 {
        self.produced.load(Ordering::Relaxed)
    }

    pub fn trip(&self, kind: LimitKind, max: u64) -> Error {
        if let Ok(mut slot) = self.tripped.lock() {
            slot.get_or_insert((kind, max));
        }
        Error::Limit { kind, max }
    }

    /// Dernier mot sur une erreur : si un plafond ou une annulation est en cause,
    /// c'est lui qu'on rapporte, quel que soit l'emballage de la bibliothèque.
    pub fn explain(&self, error: Error) -> Error {
        if self.control.cancel.is_cancelled() {
            return Error::Cancelled;
        }
        match self.tripped.lock().ok().and_then(|slot| *slot) {
            Some((kind, max)) => Error::Limit { kind, max },
            None => error,
        }
    }

    pub fn check(&self) -> Result<()> {
        self.control.check()?;
        #[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
        if let Some(max) = self.limits.duration()
            && self.started.elapsed() > max
        {
            return Err(self.trip(LimitKind::Duration, max.as_secs()));
        }
        Ok(())
    }

    pub fn count_entry(&self) -> Result<()> {
        self.check()?;
        let n = self.entries.fetch_add(1, Ordering::Relaxed) + 1;
        if n > self.limits.max_entries {
            return Err(self.trip(LimitKind::FileCount, self.limits.max_entries));
        }
        Ok(())
    }

    fn add(&self, bytes: u64) -> Result<()> {
        let total = self.produced.fetch_add(bytes, Ordering::Relaxed) + bytes;
        if total > self.limits.max_total_bytes {
            return Err(self.trip(LimitKind::TotalSize, self.limits.max_total_bytes));
        }
        if total > self.limits.ratio_floor_bytes
            && total / self.archive_bytes.max(1) > self.limits.max_ratio
        {
            return Err(self.trip(LimitKind::Ratio, self.limits.max_ratio));
        }
        self.check()
    }

    /// Enveloppe un lecteur : tout octet lu est compté.
    pub fn wrap<R: Read>(&self, inner: R) -> GuardedRead<'_, R> {
        GuardedRead { inner, guard: self, read: 0, max: self.limits.max_entry_bytes }
    }

    /// Comme `wrap`, pour un flux qui contient plusieurs fichiers.
    pub fn wrap_stream<R: Read>(&self, inner: R) -> GuardedRead<'_, R> {
        GuardedRead { inner, guard: self, read: 0, max: u64::MAX }
    }
}

pub struct GuardedRead<'g, R> {
    inner: R,
    guard: &'g Guard,
    read: u64,
    max: u64,
}

impl<R: Read> Read for GuardedRead<'_, R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.inner.read(buf)?;
        self.read += n as u64;
        if self.read > self.max {
            return Err(self.guard.trip(LimitKind::FileSize, self.max).into());
        }
        self.guard.add(n as u64)?;
        Ok(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn guard(limits: Limits, archive: u64) -> Guard {
        Guard::new(limits, Control::default(), archive)
    }

    #[test]
    fn le_rapport_arrete_une_bombe() {
        let limits = Limits { ratio_floor_bytes: 1000, max_ratio: 10, ..Limits::default() };
        let g = guard(limits, 100);
        let mut r = g.wrap(io::repeat(0).take(1_000_000));
        let err = io::copy(&mut r, &mut io::sink()).unwrap_err();
        assert!(matches!(Error::from(err), Error::Limit { kind: LimitKind::Ratio, .. }));
    }

    #[test]
    fn un_petit_fichier_tres_compresse_passe() {
        let g = guard(Limits::default(), 10);
        let mut r = g.wrap(io::repeat(0).take(1_000_000));
        assert_eq!(io::copy(&mut r, &mut io::sink()).unwrap(), 1_000_000);
    }

    #[test]
    fn annulation_immediate() {
        let g = guard(Limits::default(), 10);
        g.control().cancel.cancel();
        let err = io::copy(&mut g.wrap(io::repeat(0)), &mut io::sink()).unwrap_err();
        assert!(matches!(Error::from(err), Error::Cancelled));
    }
}
