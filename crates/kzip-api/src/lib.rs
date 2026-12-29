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
use std::io;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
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

pub(crate) struct Shared {
    config: Config,
    jobs: Jobs,
    slots: Arc<Semaphore>,
}

pub(crate) type App = Arc<Shared>;

/// Jeton aléatoire de 256 bits, en hexadécimal.
pub fn new_token() -> io::Result<String> {
    let mut bytes = [0_u8; 32];
    getrandom::fill(&mut bytes).map_err(io::Error::other)?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

pub fn router(config: Config) -> io::Result<Router> {
    if config.token.len() < 16 {
        return Err(io::Error::other("le jeton doit compter au moins 16 caractères"));
    }
    let root = config.root.as_ref().map(std::fs::canonicalize).transpose()?;
    let slots = Arc::new(Semaphore::new(config.workers.max(1)));
    let app = Arc::new(Shared { config: Config { root, ..config }, jobs: Jobs::default(), slots });
    Ok(Router::new()
        .route("/api/v1/archive/formats", get(routes::formats))
        .route("/api/v1/archive/inspect", post(routes::inspect))
        .route("/api/v1/archive/extract", post(routes::extract))
        .route("/api/v1/security/scan", post(routes::scan))
        .route("/api/v1/security/jobs/{id}", get(routes::job).delete(routes::cancel))
        .layer(axum::middleware::from_fn_with_state(Arc::clone(&app), access::check))
        // Le corps est lu au fil de l'eau, avec notre propre plafond.
        .layer(DefaultBodyLimit::disable())
        .with_state(app))
}

/// Sert l'API jusqu'à Ctrl+C. `ready` reçoit l'adresse réellement ouverte.
pub fn serve(config: Config, port: u16, ready: impl FnOnce(SocketAddr)) -> io::Result<()> {
    let runtime = tokio::runtime::Builder::new_multi_thread().enable_all().build()?;
    runtime.block_on(async {
        let router = router(config)?;
        // 127.0.0.1 en dur : aucun réglage ne peut ouvrir ce service au réseau.
        let listener = tokio::net::TcpListener::bind(("127.0.0.1", port)).await?;
        ready(listener.local_addr()?);
        axum::serve(listener, router)
            .with_graceful_shutdown(async {
                let _ = tokio::signal::ctrl_c().await;
            })
            .await
    })
}
