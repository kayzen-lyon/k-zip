//! `kzip`, la ligne de commande de K. Zip.
//!
//! Codes de sortie : 0 réussi, 1 erreur, 2 commande mal écrite, 3 menace ou doute,
//! 4 terminé mais incomplet.

mod args;
mod commands;
mod output;
mod secret;

use args::Cli;
use clap::Parser;
use std::process::ExitCode;

fn main() -> ExitCode {
    let cli = Cli::parse();
    match commands::run(cli) {
        Ok(status) => ExitCode::from(status as u8),
        Err(error) => {
            eprintln!("Erreur : {error}");
            ExitCode::from(1)
        }
    }
}
