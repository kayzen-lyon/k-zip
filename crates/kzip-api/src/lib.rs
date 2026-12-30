//! Service HTTP local, pour les logiciels qui veulent confier leurs archives à K. Zip :
//! messagerie, gestion de documents, scripts.
//!
//! Il n'écoute que sur la machine, exige un jeton, refuse les pages web et n'extrait
//! que sous un dossier choisi au démarrage.

mod access;
mod jobs;
mod routes;

use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::routing::{get, post};
use jobs::Jobs;
use kzip_core::Limits;
use kzip_security::Scanner;
use std::future::Future;
use std::io;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Semaphore;

pub struct Config {
    pub token: String,
    /// Dossier hors duquel l'API ne lit ni n'écrit. `None` : extraction désactivée.
    pub root: Option<PathBuf>,
    pub limits: Limits,
    pub max_upload_bytes: u64,
    pub scanners: Vec<Box<dyn Scanner>>,
    /// Analyses menées de front ; les suivantes attendent leur tour.
    pub workers: usize,
}

impl Config {
    pub fn new(token: String) -> Self {
        Self {
            token,
            root: None,
            limits: Limits::strict(),
            max_upload_bytes: 512 * 1024 * 1024,
            scanners: kzip_security::system_scanners(),
            workers: 2,
        }
    }
}

/// Archives reçues et pas encore traitées.
const MAX_UPLOADS: usize = 8;
const MAX_JSON: usize = 1024 * 1024;
const CLOSING: Duration = Duration::from_secs(4);
const LEFTOVER: Duration = Duration::from_secs(3600);

pub(crate) struct Shared {
    config: Config,
    jobs: Jobs,
    slots: Arc<Semaphore>,
    uploads: Arc<Semaphore>,
}

pub(crate) type App = Arc<Shared>;

/// Jeton aléatoire de 256 bits, en hexadécimal.
pub fn new_token() -> io::Result<String> {
    let mut bytes = [0_u8; 32];
    getrandom::fill(&mut bytes).map_err(io::Error::other)?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

fn shared(config: Config) -> io::Result<App> {
    if config.token.len() < 16 {
        return Err(io::Error::other("le jeton doit compter au moins 16 caractères"));
    }
    let root = config.root.as_ref().map(std::fs::canonicalize).transpose()?;
    let slots = Arc::new(Semaphore::new(config.workers.max(1)));
    let uploads = Arc::new(Semaphore::new(MAX_UPLOADS));
    Ok(Arc::new(Shared { config: Config { root, ..config }, jobs: Jobs::default(), slots, uploads }))
}

pub fn router(config: Config) -> io::Result<Router> {
    Ok(routes(shared(config)?))
}

fn routes(app: App) -> Router {
    Router::new()
        .route("/api/v1/archive/formats", get(routes::formats))
        .route("/api/v1/archive/inspect", post(routes::inspect))
        .route("/api/v1/archive/extract", post(routes::extract).layer(DefaultBodyLimit::max(MAX_JSON)))
        .route("/api/v1/security/scan", post(routes::scan))
        .route("/api/v1/security/jobs/{id}", get(routes::job).delete(routes::cancel))
        .layer(axum::middleware::from_fn_with_state(Arc::clone(&app), access::check))
        // Le corps est lu au fil de l'eau, avec notre propre plafond.
        .layer(DefaultBodyLimit::disable())
        .with_state(app)
}

/// Efface les archives laissées par un service arrêté de force. Une analyse dure deux
/// minutes au plus : au bout d'une heure, plus personne ne s'en sert.
fn sweep() {
    let Ok(entries) = std::fs::read_dir(std::env::temp_dir()) else { return };
    for entry in entries.flatten() {
        let ours = entry.file_name().to_string_lossy().starts_with(routes::TEMP_PREFIX);
        // `DirEntry::metadata` ne suit pas les liens : on n'efface qu'un vrai dossier.
        let Ok(meta) = entry.metadata() else { continue };
        let old = meta.modified().is_ok_and(|t| t.elapsed().is_ok_and(|age| age > LEFTOVER));
        if ours && old && meta.is_dir() {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

/// Interrompt les analyses et attend qu'elles aient effacé leur copie de l'archive.
async fn wind_down(app: &Shared) {
    app.jobs.cancel_all();
    let places = u32::try_from(MAX_UPLOADS).unwrap_or(u32::MAX);
    let _ = tokio::time::timeout(CLOSING, app.uploads.acquire_many(places)).await;
}

async fn listen(
    config: Config,
    port: u16,
    ready: impl FnOnce(SocketAddr),
    stop: impl Future<Output = ()> + Send + 'static,
) -> io::Result<()> {
    let app = shared(config)?;
    sweep();
    // 127.0.0.1 en dur : aucun réglage ne peut ouvrir ce service au réseau.
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", port)).await?;
    ready(listener.local_addr()?);
    let (closing, closed) = tokio::sync::oneshot::channel::<()>();
    let server = axum::serve(listener, routes(Arc::clone(&app))).with_graceful_shutdown(async move {
        stop.await;
        let _ = closing.send(());
    });
    // Une connexion restée ouverte ne retarde pas l'effacement des archives reçues.
    let ended = tokio::select! {
        _ = closed => Ok(()),
        ended = server => ended,
    };
    wind_down(&app).await;
    ended
}

fn runtime() -> io::Result<tokio::runtime::Runtime> {
    tokio::runtime::Builder::new_multi_thread().enable_all().build()
}

/// Sert l'API jusqu'à Ctrl+C. `ready` reçoit l'adresse réellement ouverte.
pub fn serve(config: Config, port: u16, ready: impl FnOnce(SocketAddr)) -> io::Result<()> {
    runtime()?.block_on(listen(config, port, ready, async {
        let _ = tokio::signal::ctrl_c().await;
    }))
}

/// Service lancé depuis une application. L'abandonner l'arrête ; `close` attend en plus
/// que les archives reçues soient effacées.
pub struct Service {
    pub address: SocketAddr,
    stop: tokio::sync::oneshot::Sender<()>,
    ended: std::sync::mpsc::Receiver<()>,
}

impl Service {
    pub fn close(self) {
        drop(self.stop);
        let _ = self.ended.recv_timeout(CLOSING);
    }
}

pub fn start(config: Config, port: u16) -> io::Result<Service> {
    let runtime = runtime()?;
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let (told, heard) = std::sync::mpsc::channel();
    let (over, ended) = std::sync::mpsc::channel();
    std::thread::Builder::new().name("kzip-api".into()).spawn(move || {
        let ready = {
            let told = told.clone();
            move |address| drop(told.send(Ok(address)))
        };
        let wait = async {
            let _ = stopped.await;
        };
        if let Err(error) = runtime.block_on(listen(config, port, ready, wait)) {
            let _ = told.send(Err(error));
        }
        let _ = over.send(());
    })?;
    let address = heard.recv().map_err(io::Error::other)??;
    Ok(Service { address, stop, ended })
}
