use crate::launch::Launch;
use crate::state::App;
use kzip_core::create::WriteOptions;
use kzip_core::duplicates::{self, DuplicateGroup};
use kzip_core::edit::{self, EditPlan, RewriteReport};
use kzip_core::extract::{self, ExtractOptions, ExtractReport, Layout, Links, Overwrite};
use kzip_core::formats::{CAPABILITIES, Capability};
use kzip_core::hash::{self, Algorithm};
use kzip_core::inputs::{self, CreateOptions, CreateReport};
use kzip_core::inspect::{self, Inspection};
use kzip_core::salvage::{self, SalvageReport};
use kzip_core::{Archive, Control, Error, Guard, Limits, Progress, Source, TestReport};
use kzip_security::{Options, Report, ScanBeforeWrite, analyze, system_scanners};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use tauri::ipc::{Channel, Response};
use tauri::{AppHandle, Manager, State};

/// Au-delà, l'aperçu renvoie vers une extraction.
const PREVIEW_MAX: u64 = 32 * 1024 * 1024;

#[derive(Debug, Serialize)]
pub struct Failure {
    code: &'static str,
    message: String,
}

impl From<Error> for Failure {
    fn from(error: Error) -> Self {
        Self { code: error.code(), message: error.to_string() }
    }
}

impl From<std::io::Error> for Failure {
    fn from(error: std::io::Error) -> Self {
        Error::from(error).into()
    }
}

type Answer<T> = Result<T, Failure>;

/// Lance un travail long hors du fil de la fenêtre, annulable, avec sa progression.
async fn work<T: Send + 'static>(
    app: AppHandle,
    job: String,
    progress: Channel<Progress>,
    run: impl FnOnce(Control) -> kzip_core::Result<T> + Send + 'static,
) -> Answer<T> {
    let token = app.state::<App>().begin(&job);
    let control = Control::new(token).on_progress(move |p| drop(progress.send(p.clone())));
    let done = tauri::async_runtime::spawn_blocking(move || run(control)).await;
    app.state::<App>().end(&job);
    match done {
        Ok(result) => result.map_err(Failure::from),
        Err(error) => Err(Failure { code: "internal", message: error.to_string() }),
    }
}

/// Lecture courte, sans suivi.
async fn quick<T: Send + 'static>(run: impl FnOnce() -> kzip_core::Result<T> + Send + 'static) -> Answer<T> {
    tauri::async_runtime::spawn_blocking(run)
        .await
        .map_err(|e| Failure { code: "internal", message: e.to_string() })?
        .map_err(Failure::from)
}

fn open(path: &Path) -> kzip_core::Result<Archive> {
    Archive::open(Source::from_path(path)?)
}

#[tauri::command]
pub fn launches(state: State<App>) -> Vec<Launch> {
    state.take_launches()
}

#[tauri::command]
pub fn cancel(job: String, state: State<App>) {
    state.cancel(&job);
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    path: PathBuf,
    name: String,
    size: u64,
    directory: bool,
}

/// Nom et taille d'éléments choisis ou déposés par l'utilisateur.
#[tauri::command]
pub fn describe(paths: Vec<PathBuf>) -> Vec<Item> {
    let item = |path: PathBuf| {
        let meta = fs::metadata(&path).ok()?;
        let name = path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned();
        Some(Item { name, size: if meta.is_file() { meta.len() } else { 0 }, directory: meta.is_dir(), path })
    };
    paths.into_iter().filter_map(item).collect()
}

#[tauri::command]
pub fn formats() -> &'static [Capability] {
    CAPABILITIES
}

/// Antivirus réellement joignables sur cette machine.
#[tauri::command]
pub async fn scanners() -> Answer<Vec<String>> {
    quick(|| Ok(system_scanners().iter().map(|s| s.info().name).collect())).await
}

#[tauri::command]
pub async fn inspect(path: PathBuf, password: Option<String>, limits: Limits) -> Answer<Inspection> {
    quick(move || {
        let archive = open(&path)?;
        let guard = Guard::new(limits, Control::default(), archive.source().len());
        inspect::inspect(&archive, password.as_deref(), &guard)
    })
    .await
}

#[tauri::command]
pub async fn read(path: PathBuf, index: usize, password: Option<String>) -> Answer<Response> {
    quick(move || {
        let archive = open(&path)?;
        let guard = Guard::new(Limits::strict(), Control::default(), archive.source().len());
        archive.read_entry(index, password.as_deref(), &guard, PREVIEW_MAX)
    })
    .await
    .map(Response::new)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtractRequest {
    path: PathBuf,
    destination: PathBuf,
    password: Option<String>,
    selection: Option<Vec<usize>>,
    overwrite: Overwrite,
    layout: Layout,
    keep_links: bool,
    scan: bool,
    limits: Limits,
}

#[tauri::command]
pub async fn extract(app: AppHandle, job: String, request: ExtractRequest, progress: Channel<Progress>) -> Answer<ExtractReport> {
    work(app, job, progress, move |control| {
        let archive = open(&request.path)?;
        let scanners = if request.scan { system_scanners() } else { Vec::new() };
        let inspector = ScanBeforeWrite { scanners: &scanners };
        let options = ExtractOptions {
            password: request.password,
            limits: request.limits,
            overwrite: request.overwrite,
            layout: request.layout,
            links: if request.keep_links { Links::KeepInside } else { Links::Block },
            selection: request.selection.map(|s| s.into_iter().collect()),
            inspector: request.scan.then_some(&inspector as _),
            ..ExtractOptions::to(request.destination)
        };
        extract::extract(&archive, &options, control)
    })
    .await
}

#[tauri::command]
pub async fn scan(app: AppHandle, job: String, path: PathBuf, password: Option<String>, limits: Limits, progress: Channel<Progress>) -> Answer<Report> {
    work(app, job, progress, move |control| {
        let archive = open(&path)?;
        let scanners = system_scanners();
        Ok(analyze(&archive, &Options { password, limits, scanners: &scanners }, &control))
    })
    .await
}

#[tauri::command]
pub async fn test(app: AppHandle, job: String, path: PathBuf, password: Option<String>, limits: Limits, progress: Channel<Progress>) -> Answer<TestReport> {
    work(app, job, progress, move |control| {
        let archive = open(&path)?;
        let guard = Guard::new(limits, control, archive.source().len());
        archive.test(password.as_deref(), &guard)
    })
    .await
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateRequest {
    inputs: Vec<PathBuf>,
    output: PathBuf,
    write: WriteOptions,
    exclude: Vec<String>,
    volume_bytes: Option<u64>,
    verify: bool,
}

#[tauri::command]
pub async fn create(app: AppHandle, job: String, request: CreateRequest, progress: Channel<Progress>) -> Answer<CreateReport> {
    work(app, job, progress, move |control| {
        let options = CreateOptions {
            write: request.write,
            exclude: request.exclude,
            volume_bytes: request.volume_bytes,
            verify: request.verify,
            // « Enregistrer sous » a déjà demandé confirmation, mais pour un seul fichier :
            // des volumes .001, .002… existants ne sont donc jamais écrasés.
            overwrite: request.volume_bytes.is_none(),
        };
        inputs::create(&request.inputs, &request.output, &options, &control)
    })
    .await
}

#[derive(Deserialize)]
pub struct ConvertRequest {
    path: PathBuf,
    output: PathBuf,
    password: Option<String>,
    write: WriteOptions,
    limits: Limits,
}

#[tauri::command]
pub async fn convert(app: AppHandle, job: String, request: ConvertRequest, progress: Channel<Progress>) -> Answer<RewriteReport> {
    work(app, job, progress, move |control| {
        let r = request;
        edit::convert(&open(&r.path)?, r.password.as_deref(), &r.output, &r.write, &r.limits, &control)
    })
    .await
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EditRequest {
    path: PathBuf,
    write: WriteOptions,
    remove: Vec<String>,
    rename: Vec<(String, String)>,
    add: Vec<PathBuf>,
}

#[tauri::command]
pub async fn edit(app: AppHandle, job: String, request: EditRequest, limits: Limits, progress: Channel<Progress>) -> Answer<RewriteReport> {
    work(app, job, progress, move |control| {
        let plan = EditPlan { remove: request.remove, rename: request.rename, add: request.add, ..EditPlan::default() };
        edit::edit(&request.path, &request.write, &plan, &limits, &control)
    })
    .await
}

#[tauri::command]
pub async fn repair(app: AppHandle, job: String, path: PathBuf, output: PathBuf, progress: Channel<Progress>) -> Answer<SalvageReport> {
    work(app, job, progress, move |control| {
        let source = Source::from_path(&path)?;
        let guard = Guard::new(Limits::default(), control, source.len());
        // Écrit à côté, puis renomme : l'archive abîmée n'est jamais remplacée à moitié.
        let partial = output.with_extension("zip.partiel");
        let file = fs::OpenOptions::new().read(true).write(true).create(true).truncate(true).open(&partial)?;
        let done = salvage::salvage_zip(&source, Box::new(file), &guard);
        match done {
            Ok(report) => {
                fs::rename(&partial, &output)?;
                kzip_core::motw::copy(&path, &output);
                Ok(report)
            }
            Err(error) => {
                let _ = fs::remove_file(&partial);
                Err(error)
            }
        }
    })
    .await
}

#[tauri::command]
pub async fn digest(app: AppHandle, job: String, path: PathBuf, algorithm: Algorithm, progress: Channel<Progress>) -> Answer<String> {
    work(app, job, progress, move |control| {
        hash::digest(&mut fs::File::open(path)?, algorithm, &control)
    })
    .await
}

#[tauri::command]
pub async fn duplicates(app: AppHandle, job: String, paths: Vec<PathBuf>, progress: Channel<Progress>) -> Answer<Vec<DuplicateGroup>> {
    work(app, job, progress, move |control| duplicates::find(&paths, &control)).await
}

#[derive(Serialize)]
pub struct ServiceInfo {
    url: String,
    token: String,
}

/// Service local pour d'autres logiciels. Éteint par défaut, jamais ouvert au réseau.
#[tauri::command]
pub fn service_start(port: u16, root: Option<PathBuf>, state: State<App>) -> Answer<ServiceInfo> {
    let token = kzip_api::new_token()?;
    let config = kzip_api::Config { root, ..kzip_api::Config::new(token.clone()) };
    let service = kzip_api::start(config, port)?;
    let url = format!("http://{}/api/v1", service.address);
    state.set_service(Some(service));
    Ok(ServiceInfo { url, token })
}

#[tauri::command]
pub fn service_stop(state: State<App>) {
    state.set_service(None);
}
