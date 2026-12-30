use crate::App;
use crate::jobs::JobState;
use axum::Json;
use axum::body::Body;
use axum::extract::{Path as UrlPath, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use futures_util::StreamExt;
use kzip_core::extract::{ExtractOptions, ExtractReport, Layout, Overwrite};
use kzip_core::formats::{CAPABILITIES, Capability};
use kzip_core::inspect::{self, Inspection};
use kzip_core::{Archive, Control, Error, Guard, Source, paths};
use kzip_security::{Options, ScanBeforeWrite, analyze};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tempfile::TempDir;
use tokio::io::AsyncWriteExt;
use tokio::sync::OwnedSemaphorePermit;

pub(crate) const TEMP_PREFIX: &str = "kzip-api-";
/// Constats rendus au plus : une archive de 50 000 scripts ne doit pas noyer la réponse.
const MAX_FINDINGS: usize = 500;
const PASSWORD_HEADER: &str = "x-kzip-password";

pub struct ApiError {
    status: StatusCode,
    code: &'static str,
    message: String,
}

impl ApiError {
    pub fn new(status: StatusCode, code: &'static str, message: impl Into<String>) -> Self {
        Self { status, code, message: message.into() }
    }

    fn internal(error: impl std::fmt::Display) -> Self {
        Self::new(StatusCode::INTERNAL_SERVER_ERROR, "internal", error.to_string())
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let body = serde_json::json!({ "error": { "code": self.code, "message": self.message } });
        (self.status, Json(body)).into_response()
    }
}

impl From<Error> for ApiError {
    fn from(error: Error) -> Self {
        let status = match &error {
            Error::Io(e) if e.kind() == std::io::ErrorKind::NotFound => StatusCode::NOT_FOUND,
            Error::Io(_) => StatusCode::INTERNAL_SERVER_ERROR,
            Error::AlreadyExists(_) => StatusCode::CONFLICT,
            Error::Limit { .. } => StatusCode::PAYLOAD_TOO_LARGE,
            Error::Invalid(_) | Error::UnsafePath(_) => StatusCode::BAD_REQUEST,
            _ => StatusCode::UNPROCESSABLE_ENTITY,
        };
        Self::new(status, error.code(), error.to_string())
    }
}

type ApiResult<T> = Result<Json<T>, ApiError>;

/// Le décodage est un calcul long : il ne doit pas bloquer les fils du serveur.
async fn blocking<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Result<T, ApiError> {
    tokio::task::spawn_blocking(work).await.map_err(ApiError::internal)
}

pub async fn formats() -> Json<&'static [Capability]> {
    Json(CAPABILITIES)
}

#[derive(Deserialize)]
pub struct Upload {
    /// Nom d'origine : il aide à reconnaître les formats sans signature.
    name: Option<String>,
}

/// Enregistre le corps dans un dossier temporaire privé, sans dépasser le plafond.
async fn receive(app: &App, upload: &Upload, body: Body) -> Result<(TempDir, PathBuf), ApiError> {
    let folder = tempfile::Builder::new().prefix(TEMP_PREFIX).tempdir().map_err(ApiError::internal)?;
    let raw = upload.name.as_deref().unwrap_or("archive");
    let name = paths::clean(raw, true).components.pop().unwrap_or_else(|| "archive".into());
    let path = folder.path().join(name);
    let mut file = tokio::fs::File::create(&path).await.map_err(ApiError::internal)?;
    let mut stream = body.into_data_stream();
    let mut total = 0_u64;
    while let Some(chunk) = stream.next().await {
        let chunk = chunk
            .map_err(|_| ApiError::new(StatusCode::BAD_REQUEST, "upload", "envoi interrompu"))?;
        total += chunk.len() as u64;
        if total > app.config.max_upload_bytes {
            return Err(ApiError::new(StatusCode::PAYLOAD_TOO_LARGE, "limit", "archive trop volumineuse"));
        }
        file.write_all(&chunk).await.map_err(ApiError::internal)?;
    }
    if total == 0 {
        return Err(ApiError::new(StatusCode::BAD_REQUEST, "invalid", "le corps de la requête est vide"));
    }
    file.flush().await.map_err(ApiError::internal)?;
    Ok((folder, path))
}

/// Réserve une place avant de recevoir quoi que ce soit : le disque temporaire ne peut
/// donc jamais porter plus de quelques envois à la fois.
fn place(app: &App) -> Result<OwnedSemaphorePermit, ApiError> {
    Arc::clone(&app.uploads)
        .try_acquire_owned()
        .map_err(|_| ApiError::new(StatusCode::TOO_MANY_REQUESTS, "busy", "trop d'archives en attente"))
}

fn password(headers: &HeaderMap) -> Option<String> {
    let value = headers.get(PASSWORD_HEADER)?;
    Some(String::from_utf8_lossy(value.as_bytes()).into_owned())
}

pub async fn inspect(
    State(app): State<App>,
    Query(upload): Query<Upload>,
    headers: HeaderMap,
    body: Body,
) -> ApiResult<Inspection> {
    let _place = place(&app)?;
    let (folder, path) = receive(&app, &upload, body).await?;
    let password = password(&headers);
    let _slot = app.slots.acquire().await.map_err(ApiError::internal)?;
    let limits = app.config.limits.clone();
    let inspection = blocking(move || {
        let _folder = folder;
        let archive = Archive::open(Source::from_path(&path)?)?;
        let guard = Guard::new(limits, Control::default(), archive.source().len());
        inspect::inspect(&archive, password.as_deref(), &guard)
    })
    .await??;
    Ok(Json(inspection))
}

#[derive(Serialize)]
pub struct Accepted {
    id: String,
    state: &'static str,
}

pub async fn scan(
    State(app): State<App>,
    Query(upload): Query<Upload>,
    headers: HeaderMap,
    body: Body,
) -> Result<(StatusCode, Json<Accepted>), ApiError> {
    let place = place(&app)?;
    let (folder, path) = receive(&app, &upload, body).await?;
    let password = password(&headers);
    let id = crate::new_token().map_err(ApiError::internal)?;
    let cancel = app.jobs.start(id.clone());
    let (shared, job) = (Arc::clone(&app), id.clone());
    tokio::spawn(async move {
        let _place = place;
        let _slot = shared.slots.acquire().await;
        let worker = Arc::clone(&shared);
        let control = Control::new(cancel);
        let outcome = blocking(move || {
            let _folder = folder;
            let archive = Archive::open(Source::from_path(&path)?)?;
            let options = Options {
                password,
                limits: worker.config.limits.clone(),
                scanners: &worker.config.scanners,
            };
            let report = analyze(&archive, &options, &control);
            control.check().map(|()| report)
        })
        .await;
        let state = match outcome {
            Ok(Ok(report)) => JobState::Done { report: Box::new(report.capped(MAX_FINDINGS)) },
            Ok(Err(Error::Cancelled)) => JobState::Cancelled,
            Ok(Err(error)) => JobState::Failed { error: error.to_string() },
            Err(error) => JobState::Failed { error: error.message },
        };
        shared.jobs.finish(&job, state);
    });
    Ok((StatusCode::ACCEPTED, Json(Accepted { id, state: "running" })))
}

fn unknown_job() -> ApiError {
    ApiError::new(StatusCode::NOT_FOUND, "not_found", "analyse inconnue ou expirée")
}

pub async fn job(State(app): State<App>, UrlPath(id): UrlPath<String>) -> ApiResult<JobState> {
    app.jobs.get(&id).map(Json).ok_or_else(unknown_job)
}

pub async fn cancel(State(app): State<App>, UrlPath(id): UrlPath<String>) -> Result<StatusCode, ApiError> {
    if app.jobs.cancel(&id) { Ok(StatusCode::NO_CONTENT) } else { Err(unknown_job()) }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExtractRequest {
    /// Chemins relatifs au dossier ouvert à l'API.
    archive: String,
    destination: String,
    password: Option<String>,
    #[serde(default)]
    overwrite: Overwrite,
    #[serde(default)]
    layout: Layout,
}

/// Ramène un chemin demandé sous `root`, ou le refuse.
fn under_root(root: &Path, requested: &str) -> Result<PathBuf, ApiError> {
    let refused = || ApiError::new(StatusCode::BAD_REQUEST, "unsafe_path", "chemin hors du dossier autorisé");
    let clean = paths::clean(requested, cfg!(windows));
    if !clean.issues.is_empty() {
        return Err(refused());
    }
    let path = clean.components.iter().fold(root.to_path_buf(), |p, c| p.join(c));
    // Le premier parent existant, liens résolus, doit rester sous la racine.
    let existing = path.ancestors().find(|p| p.exists()).ok_or_else(refused)?;
    let real = std::fs::canonicalize(existing).map_err(ApiError::internal)?;
    if real.starts_with(root) { Ok(path) } else { Err(refused()) }
}

pub async fn extract(
    State(app): State<App>,
    Json(request): Json<ExtractRequest>,
) -> ApiResult<ExtractReport> {
    let root = app.config.root.clone().ok_or_else(|| {
        ApiError::new(StatusCode::FORBIDDEN, "disabled", "extraction désactivée : démarrez le service avec --root")
    })?;
    let source = under_root(&root, &request.archive)?;
    let destination = under_root(&root, &request.destination)?;
    let _slot = app.slots.acquire().await.map_err(ApiError::internal)?;
    let worker = Arc::clone(&app);
    let outcome = blocking(move || {
        let archive = Archive::open(Source::from_path(&source)?)?;
        let inspector = ScanBeforeWrite { scanners: &worker.config.scanners };
        let options = ExtractOptions {
            password: request.password,
            limits: worker.config.limits.clone(),
            overwrite: request.overwrite,
            layout: request.layout,
            inspector: Some(&inspector),
            ..ExtractOptions::to(destination)
        };
        kzip_core::extract::extract(&archive, &options, Control::default())
    })
    .await?;
    // Le chemin complet de la machine ne regarde pas l'appelant.
    let mut report = outcome.map_err(|error| {
        let error = ApiError::from(error);
        ApiError { message: error.message.replace(&*root.to_string_lossy(), ""), ..error }
    })?;
    report.destination = report.destination.strip_prefix(&root).map(Path::to_path_buf).unwrap_or_default();
    Ok(Json(report))
}
