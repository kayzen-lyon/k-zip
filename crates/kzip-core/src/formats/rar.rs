//! RAR 1.3 à 7, en lecture seule. K. Zip n'écrit pas ce format : voir docs/ADR.md.

use super::{Adapter, Flow, Quirk, ReadCtx, Sink};
use crate::{Entry, EntryKind, Error, LimitKind, Result, Source};
use rars::{Archive, ArchiveFamily, ArchiveMember, ArchiveReadOptions, ArchiveReader, ErrorKind};
use std::io;

pub struct Rar;

fn map_err(error: rars::Error, ctx: &ReadCtx) -> Error {
    if let Some(ours) = Error::find_in(&error) {
        return ours;
    }
    match error.kind() {
        ErrorKind::PasswordRequired => Error::PasswordRequired,
        ErrorKind::BadPassword => Error::BadPassword,
        ErrorKind::UnsupportedFeature | ErrorKind::UnsupportedFormat => {
            Error::UnsupportedFeature(error.to_string())
        }
        ErrorKind::ResourceLimit => {
            ctx.guard.trip(LimitKind::Memory, ctx.guard.limits().max_memory_bytes)
        }
        ErrorKind::Cancelled => Error::Cancelled,
        _ => Error::corrupt(error),
    }
}

fn options<'a>(ctx: &ReadCtx<'a>) -> ArchiveReadOptions<'a> {
    let limits = ctx.guard.limits();
    ArchiveReadOptions::with_optional_password(ctx.password.map(str::as_bytes))
        .with_max_header_count(limits.max_entries.saturating_mul(2))
        .with_max_rar50_dictionary_bytes(limits.max_memory_bytes)
        .with_max_member_output_bytes(limits.max_entry_bytes)
        .with_max_total_output_bytes(limits.max_total_bytes)
}

struct Opened {
    volumes: Vec<Archive>,
    entries: Vec<Entry>,
    /// Entrées avec contenu, dans l'ordre où la bibliothèque les rend.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    names: Vec<Vec<u8>>,
    missing_volume: bool,
}

fn open(ctx: &ReadCtx) -> Result<Opened> {
    let first = ArchiveReader::read_reader_with_options(ctx.source.open()?, options(ctx))
        .map_err(|e| map_err(e, ctx))?;
    if first.is_first_volume() == Some(false) {
        return Err(Error::Invalid("ouvrez le premier volume de cette archive RAR".into()));
    }
    let (volumes, missing_volume) = collect_volumes(ctx, first)?;
    let members: Vec<ArchiveMember> = if volumes.len() > 1 {
        rars::volume_members(&volumes).map_err(|e| map_err(e, ctx))?
    } else {
        volumes[0].members().collect()
    };
    let entries = members.iter().enumerate().map(|(i, m)| describe(i, m)).collect();
    let names = members.into_iter().map(|m| m.meta.name).collect();
    Ok(Opened { volumes, entries, names, missing_volume })
}

fn collect_volumes(ctx: &ReadCtx, first: Archive) -> Result<(Vec<Archive>, bool)> {
    let mut volumes = vec![first];
    if !volumes[0].is_volume() {
        return Ok((volumes, false));
    }
    let Some(path) = ctx.source.path() else { return Ok((volumes, true)) };
    loop {
        let last = volumes.last().and_then(Archive::has_next_volume);
        if last == Some(false) {
            return Ok((volumes, false));
        }
        let next = volumes[0].volume_path(path, volumes.len()).filter(|p| p.is_file());
        let Some(next) = next else {
            // Sans indication dans l'en-tête, l'absence de fichier marque la fin.
            return Ok((volumes, last == Some(true)));
        };
        ctx.guard.check()?;
        let volume = ArchiveReader::read_path_with_options(next, options(ctx))
            .map_err(|e| map_err(e, ctx))?;
        volumes.push(volume);
    }
}

fn describe(index: usize, member: &ArchiveMember) -> Entry {
    let meta = &member.meta;
    let unix = match meta.family {
        ArchiveFamily::Rar50Plus => meta.host_os == Some(1),
        _ => meta.host_os == Some(3),
    };
    let mode = unix.then_some(meta.file_attr as u32);
    let link = member.readable_redirection();
    let kind = match link.map(|l| l.redirection_type) {
        _ if meta.is_directory => EntryKind::Directory,
        Some(1..=3) => EntryKind::Symlink,
        Some(_) => EntryKind::Hardlink,
        None => mode.map_or(EntryKind::File, Entry::kind_from_mode),
    };
    let path = String::from_utf8_lossy(&meta.name).into_owned();
    Entry {
        size: Some(meta.unpacked_size),
        compressed_size: Some(meta.packed_size),
        encrypted: meta.is_encrypted,
        modified: meta.modification_time().map(|t| t.unix_seconds()),
        mode,
        link_target: link.map(|l| String::from_utf8_lossy(&l.target_name).into_owned()),
        method: Some(if meta.is_stored { "Stocké" } else { meta.family.as_str() }.to_owned()),
        crc32: member.crc32(),
        ..Entry::new(index, path, kind)
    }
}

/// Un lien RAR 4 range sa cible dans son contenu : on le traite comme un fichier à lire.
fn has_data(entry: &Entry) -> bool {
    entry.is_file() || (entry.kind == EntryKind::Symlink && entry.link_target.is_none())
}

impl Adapter for Rar {
    fn list(&self, ctx: &ReadCtx) -> Result<Vec<Entry>> {
        let opened = open(ctx)?;
        for _ in &opened.entries {
            ctx.guard.count_entry()?;
        }
        Ok(opened.entries)
    }

    fn read(
        &self,
        ctx: &ReadCtx,
        wanted: &dyn Fn(&Entry) -> bool,
        sink: &mut dyn Sink,
    ) -> Result<()> {
        let opened = open(ctx)?;
        if opened.missing_volume {
            return Err(Error::Corrupt("il manque un volume de cette archive RAR".into()));
        }
        let selected: Vec<bool> = opened.entries.iter().map(wanted).collect();
        let locked = opened.entries.iter().zip(&selected).any(|(e, s)| *s && e.encrypted);
        if locked && ctx.password.is_none() {
            return Err(Error::PasswordRequired);
        }
        for _ in &opened.entries {
            ctx.guard.count_entry()?;
        }
        engine::run(ctx, &opened, &selected, sink)
    }

    fn quirks(&self, source: &Source) -> Result<Vec<Quirk>> {
        let archive = ArchiveReader::read_reader(source.open()?);
        Ok(match archive {
            Ok(a) if a.sfx_offset() > 0 => vec![Quirk::PrefixData],
            _ => Vec::new(),
        })
    }
}

/// Livre un contenu, ou transforme un vieux lien en entrée avec cible.
fn deliver(entry: &Entry, data: &mut dyn io::Read, sink: &mut dyn Sink) -> Result<Flow> {
    if entry.kind != EntryKind::Symlink {
        return sink.entry(entry, data);
    }
    let mut target = Vec::new();
    io::Read::take(data, 4096).read_to_end(&mut target)?;
    let link = Entry {
        link_target: Some(String::from_utf8_lossy(&target).into_owned()),
        ..entry.clone()
    };
    sink.entry(&link, &mut io::empty())
}
use std::io::Read as _;

/// Dans un navigateur il n'y a pas de fil d'exécution : chaque fichier est décodé
/// en mémoire, sous le plafond des options.
#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
mod engine {
    use super::*;

    pub(super) fn run(
        ctx: &ReadCtx,
        opened: &Opened,
        selected: &[bool],
        sink: &mut dyn Sink,
    ) -> Result<()> {
        for (index, entry) in opened.entries.iter().enumerate().filter(|(i, _)| selected[*i]) {
            let flow = if has_data(entry) {
                match opened.volumes[0].read_member_at_with_options(index, options(ctx)) {
                    Ok(data) => {
                        let data = data.unwrap_or_default();
                        deliver(entry, &mut ctx.guard.wrap(data.as_slice()), sink)?
                    }
                    Err(e) => sink.failed(entry, map_err(e, ctx))?,
                }
            } else {
                sink.entry(entry, &mut io::empty())?
            };
            if flow == Flow::Stop {
                break;
            }
        }
        Ok(())
    }
}

/// La bibliothèque « pousse » les octets, nos destinations les « tirent ». Un fil
/// décode, un canal borné fait le lien : la mémoire reste constante.
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod engine {
    use super::*;
    use std::io::{Read, Write};
    use std::sync::Mutex;
    use std::sync::mpsc::{Receiver, SyncSender, sync_channel};

    enum Message {
        Start(usize),
        Data(Vec<u8>),
        Failed(usize, Error),
    }

    struct Pipe(SyncSender<Message>);

    impl Write for Pipe {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.0
                .send(Message::Data(buf.to_vec()))
                .map_err(|_| io::Error::from(io::ErrorKind::BrokenPipe))?;
            Ok(buf.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    struct Incoming<'a> {
        rx: &'a Receiver<Message>,
        chunk: io::Cursor<Vec<u8>>,
        /// Message reçu en trop, qui concerne la suite.
        next: Option<Message>,
        done: bool,
    }

    impl Incoming<'_> {
        fn pull(&mut self) -> io::Result<bool> {
            if self.done {
                return Ok(false);
            }
            match self.rx.recv() {
                Ok(Message::Data(data)) => {
                    self.chunk = io::Cursor::new(data);
                    return Ok(true);
                }
                Ok(Message::Failed(_, error)) => {
                    self.done = true;
                    return Err(error.into());
                }
                Ok(start) => self.next = Some(start),
                Err(_) => {}
            }
            self.done = true;
            Ok(false)
        }
    }

    impl Read for Incoming<'_> {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            loop {
                let n = self.chunk.read(buf)?;
                if n > 0 || buf.is_empty() || !self.pull()? {
                    return Ok(n);
                }
            }
        }
    }

    pub(super) fn run(
        ctx: &ReadCtx,
        opened: &Opened,
        selected: &[bool],
        sink: &mut dyn Sink,
    ) -> Result<()> {
        let token = rars::ReadCancellation::default();
        std::thread::scope(|scope| {
            let (tx, rx) = sync_channel(16);
            let worker = scope.spawn(|| decode(ctx, opened, selected, tx, &token));
            let consumed = consume(ctx, opened, selected, &rx, sink);
            let stopped = !matches!(consumed, Ok(Flow::Continue));
            if stopped {
                token.cancel();
            }
            drop(rx);
            let decoded = worker
                .join()
                .unwrap_or_else(|_| Err(Error::Corrupt("le décodeur RAR s'est arrêté".into())));
            match consumed {
                Ok(Flow::Continue) => decoded,
                Ok(Flow::Stop) => Ok(()),
                Err(error) => Err(error),
            }
        })
    }

    fn decode(
        ctx: &ReadCtx,
        opened: &Opened,
        selected: &[bool],
        tx: SyncSender<Message>,
        token: &rars::ReadCancellation,
    ) -> Result<()> {
        // Les noms peuvent se répéter : on avance toujours, on ne revient jamais.
        let cursor = Mutex::new((0_usize, 0_usize));
        let locate = |name: &[u8]| -> usize {
            let mut state = cursor.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            let found = opened.names[state.0..].iter().position(|n| n == name).map(|p| p + state.0);
            if let Some(index) = found {
                *state = (index + 1, index);
            }
            state.1
        };
        let current = |name: &[u8]| -> usize {
            let last = cursor.lock().unwrap_or_else(std::sync::PoisonError::into_inner).1;
            if opened.names.get(last).is_some_and(|n| n == name) { last } else { locate(name) }
        };
        let failures = Mutex::new(tx.clone());
        let failed = std::sync::atomic::AtomicBool::new(false);
        let on_error = |member: &ArchiveMember, error: &rars::Error| {
            let ours = map_err(error.clone(), ctx);
            if ours.is_fatal() {
                return Ok(rars::ExtractionErrorAction::Abort);
            }
            failed.store(true, std::sync::atomic::Ordering::Relaxed);
            let message = Message::Failed(current(&member.meta.name), ours);
            let sent = failures
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .send(message)
                .is_ok();
            Ok(if sent { rars::ExtractionErrorAction::Continue } else { rars::ExtractionErrorAction::Abort })
        };
        let start = |index: usize| -> rars::Result<Box<dyn Write>> {
            let _ = tx.send(Message::Start(index));
            Ok(Box::new(Pipe(tx.clone())))
        };
        let keep = |index: usize| selected[index] && has_data(&opened.entries[index]);
        let options = options(ctx).with_cancellation(token);

        let outcome = if let [single] = opened.volumes.as_slice() {
            single
                .extract_with_control_and_errors(
                    options,
                    |member| {
                        let index = locate(&member.meta.name);
                        if keep(index) {
                            Ok(rars::ExtractionDecision::Extract(start(index)?))
                        } else {
                            Ok(rars::ExtractionDecision::Skip)
                        }
                    },
                    on_error,
                )
                .map(drop)
        } else {
            rars::extract_volumes_to_with_options(
                &opened.volumes,
                options.with_member_error_handler(&on_error),
                |meta| {
                    let index = locate(&meta.name);
                    if keep(index) { start(index) } else { Ok(Box::new(io::sink())) }
                },
            )
        };
        match outcome {
            Ok(()) => Ok(()),
            Err(error) => {
                let ours = map_err(error, ctx);
                let reported = failed.load(std::sync::atomic::Ordering::Relaxed);
                if reported && !ours.is_fatal() { Ok(()) } else { Err(ours) }
            }
        }
    }

    fn consume(
        ctx: &ReadCtx,
        opened: &Opened,
        selected: &[bool],
        rx: &Receiver<Message>,
        sink: &mut dyn Sink,
    ) -> Result<Flow> {
        let mut without_data = opened
            .entries
            .iter()
            .filter(|e| selected[e.index] && !has_data(e))
            .peekable();
        let mut pending = None;
        loop {
            let message = match pending.take() {
                Some(m) => m,
                None => match rx.recv() {
                    Ok(m) => m,
                    Err(_) => break,
                },
            };
            let index = match &message {
                Message::Start(i) | Message::Failed(i, _) => *i,
                Message::Data(_) => continue,
            };
            while let Some(entry) = without_data.next_if(|e| e.index < index) {
                if sink.entry(entry, &mut io::empty())? == Flow::Stop {
                    return Ok(Flow::Stop);
                }
            }
            let entry = &opened.entries[index];
            let flow = if let Message::Failed(_, error) = message {
                sink.failed(entry, error)?
            } else {
                let mut data =
                    Incoming { rx, chunk: io::Cursor::default(), next: None, done: false };
                let flow = deliver(entry, &mut ctx.guard.wrap(&mut data), sink)?;
                pending = data.next.take();
                flow
            };
            if flow == Flow::Stop {
                return Ok(Flow::Stop);
            }
        }
        for entry in without_data {
            if sink.entry(entry, &mut io::empty())? == Flow::Stop {
                return Ok(Flow::Stop);
            }
        }
        Ok(Flow::Continue)
    }
}
