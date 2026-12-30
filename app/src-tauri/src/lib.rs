//! Fenêtre de K. Zip. Ce programme relie l'interface au moteur, sans logique d'archive.

mod commands;
mod launch;
mod service;
mod state;

use launch::Launch;
use state::App;
use tauri::{Emitter, Manager};

pub fn run() {
    // Avant toute fenêtre : ce mode n'en ouvre aucune et ne rejoint pas celle déjà ouverte.
    if std::env::args_os().nth(1).is_some_and(|a| a == service::OPTION) {
        if let Err(error) = service::run(std::io::stdin().lock(), std::io::stdout().lock()) {
            eprintln!("Service K. Zip : {error}");
            std::process::exit(1);
        }
        return;
    }
    let mut builder = tauri::Builder::default();
    // Doit être déclaré en premier : une seconde ouverture rejoint la fenêtre en place.
    builder = builder.plugin(tauri_plugin_single_instance::init(|app, args, _folder| {
        if let Some(launch) = Launch::from_args(args.into_iter().skip(1)) {
            app.state::<App>().queue(launch);
            let _ = app.emit("launch", ());
        }
        if let Some(window) = app.get_webview_window("main") {
            let _ = window.unminimize();
            let _ = window.set_focus();
        }
    }));
    let app = builder
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(App::with(Launch::from_args(std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned()))))
        .invoke_handler(tauri::generate_handler![
            commands::launches,
            commands::describe,
            commands::formats,
            commands::scanners,
            commands::inspect,
            commands::read,
            commands::extract,
            commands::scan,
            commands::test,
            commands::create,
            commands::convert,
            commands::edit,
            commands::repair,
            commands::digest,
            commands::duplicates,
            commands::cancel,
            commands::service_start,
            commands::service_stop,
        ])
        .build(tauri::generate_context!());
    match app {
        Ok(app) => app.run(|_app, _event| {
            // macOS ne passe pas les fichiers en argument, mais par un événement.
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Opened { urls } = _event {
                let paths = urls.iter().filter_map(|u| u.to_file_path().ok()).collect();
                _app.state::<App>().queue(Launch::open(paths));
                let _ = _app.emit("launch", ());
            }
        }),
        Err(error) => {
            eprintln!("K. Zip n'a pas pu démarrer : {error}");
            std::process::exit(1);
        }
    }
}
