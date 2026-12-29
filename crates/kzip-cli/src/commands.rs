use crate::args::{Cli, Command, LimitArgs, Shape};
use crate::output::{Ui, safe, size};
use crate::secret;
use kzip_core::create::{WriteOptions, format_from_name};
use kzip_core::edit::{self, EditPlan};
use kzip_core::extract::{self, ExtractOptions, ExtractReport, Links};
use kzip_core::formats::CAPABILITIES;
use kzip_core::inputs::{self, CreateOptions};
use kzip_core::inspect::{Finding, Severity};
use kzip_core::{Archive, Entry, Error, Guard, Limits, Result, Source, duplicates, hash, salvage, split};
use kzip_security::{Options, ScanBeforeWrite, Verdict, analyze, system_scanners};
use std::collections::HashSet;
use std::fs;
use std::path::Path;

#[derive(Clone, Copy)]
pub enum Status {
    Done = 0,
    Threat = 3,
    Partial = 4,
}

fn limits(args: &LimitArgs) -> Limits {
    let base = if args.strict { Limits::strict() } else { Limits::default() };
    Limits {
        max_total_bytes: args.max_size.unwrap_or(base.max_total_bytes),
        max_entries: args.max_files.unwrap_or(base.max_entries),
        max_ratio: args.max_ratio.unwrap_or(base.max_ratio),
        max_seconds: args.max_seconds.unwrap_or(base.max_seconds),
        ..base
    }
}

fn write_options(output: &Path, shape: &Shape, password: Option<String>) -> Result<WriteOptions> {
    let name = output.file_name().unwrap_or_default().to_string_lossy();
    let format = format_from_name(&name).ok_or_else(|| {
        Error::Invalid(format!("« {name} » : extension inconnue. Exemples : .zip, .7z, .tar.zst"))
    })?;
    Ok(WriteOptions {
        format,
        level: shape.level,
        password,
        encrypt_names: shape.hide_names,
        zip_method: shape.method.into(),
        threads: shape.threads,
    })
}

fn open(path: &Path) -> Result<Archive> {
    Archive::open(Source::from_path(path)?)
}

fn print_finding(f: &Finding) {
    let mark = match f.severity {
        Severity::Danger => "DANGER",
        Severity::Warning => "ATTENTION",
        Severity::Info => "info",
    };
    let code = serde_json::to_value(f.code).ok().and_then(|v| v.as_str().map(str::to_owned));
    let place = f.path.as_deref().map(safe).unwrap_or_default();
    let detail = f.detail.as_deref().map(|d| format!(" ({})", safe(d))).unwrap_or_default();
    println!("  {mark:<9} {:<20} {place}{detail}", code.unwrap_or_default());
}

fn print_extraction(r: &ExtractReport) {
    println!("{} fichiers extraits ({}) dans {}", r.files, size(r.bytes), r.destination.display());
    for s in &r.skipped {
        let reason = serde_json::to_value(s.reason).ok().and_then(|v| v.as_str().map(str::to_owned));
        println!("  écarté : {} [{}]", safe(&s.path), reason.unwrap_or_default());
    }
    for n in &r.renamed {
        println!("  renommé : {} → {}", safe(&n.from), safe(&n.to));
    }
    for f in &r.failures {
        println!("  abîmé : {} ({})", safe(&f.path), f.message);
    }
}

fn select(entries: &[Entry], only: &[String]) -> Result<Option<HashSet<usize>>> {
    if only.is_empty() {
        return Ok(None);
    }
    let wanted = |path: &str| {
        only.iter().any(|o| {
            let o = o.trim_end_matches('/');
            path.trim_end_matches('/') == o || path.strip_prefix(o).is_some_and(|r| r.starts_with('/'))
        })
    };
    let chosen: HashSet<usize> = entries.iter().filter(|e| wanted(&e.path)).map(|e| e.index).collect();
    if chosen.is_empty() {
        return Err(Error::Invalid("aucune entrée ne correspond".into()));
    }
    Ok(Some(chosen))
}

pub fn run(cli: Cli) -> Result<Status> {
    let ui = Ui { json: cli.json, quiet: cli.quiet };
    match cli.command {
        Command::Create { archive, inputs, shape, password, exclude, volumes, verify, overwrite } => {
            let secret = secret::read(&password, true)?;
            let write = write_options(&archive, &shape, secret)?;
            let options = CreateOptions { write, exclude, volume_bytes: volumes, verify, overwrite };
            let report = inputs::create(&inputs, &archive, &options, &ui.control())?;
            ui.clear_line();
            ui.show(&report, |r| {
                let share = (r.output_bytes * 100).checked_div(r.input_bytes).unwrap_or(100);
                println!("{} fichiers, {} → {} ({share} %)", r.files, size(r.input_bytes), size(r.output_bytes));
                r.outputs.iter().for_each(|o| println!("  {}", o.display()));
            })?;
            Ok(Status::Done)
        }
        Command::Extract { archive, output, only, password, if_exists, folder, links, no_scan, limits: l } => {
            let archive = open(&archive)?;
            let password = secret::read(&password, false)?;
            let limits = limits(&l);
            let control = ui.control();
            let listing = Guard::new(limits.clone(), control.clone(), archive.source().len());
            let selection = select(&archive.list(password.as_deref(), &listing)?, &only)?;
            let scanners = if no_scan { Vec::new() } else { system_scanners() };
            let inspector = ScanBeforeWrite { scanners: &scanners };
            let options = ExtractOptions {
                password,
                limits,
                overwrite: if_exists.into(),
                layout: folder.into(),
                links: if links { Links::KeepInside } else { Links::Block },
                selection,
                inspector: (!no_scan).then_some(&inspector as _),
                ..ExtractOptions::to(output)
            };
            let report = extract::extract(&archive, &options, control)?;
            ui.clear_line();
            ui.show(&report, print_extraction)?;
            let rejected = report.skipped.iter().any(|s| s.reason == extract::SkipReason::RejectedByScanner);
            Ok(if rejected {
                Status::Threat
            } else if report.is_clean() {
                Status::Done
            } else {
                Status::Partial
            })
        }
        Command::List { archive, password } => {
            let archive = open(&archive)?;
            let password = secret::read(&password, false)?;
            let guard = Guard::new(Limits::default(), ui.control(), archive.source().len());
            let entries = archive.list(password.as_deref(), &guard)?;
            ui.show(&entries, |entries| {
                for e in entries {
                    let lock = if e.encrypted { "🔒" } else { "  " };
                    println!("{:>10} {lock} {}", e.size.map(size).unwrap_or_default(), safe(&e.path));
                }
                println!("{} entrées, format {}", entries.len(), archive.format().label());
            })?;
            Ok(Status::Done)
        }
        Command::Test { archive, password } => {
            let archive = open(&archive)?;
            let password = secret::read(&password, false)?;
            let guard = Guard::new(Limits::default(), ui.control(), archive.source().len());
            let report = archive.test(password.as_deref(), &guard)?;
            ui.show(&report, |r| {
                println!("{} fichiers relus ({})", r.files, size(r.bytes));
                r.failures.iter().for_each(|f| println!("  abîmé : {} ({})", safe(&f.path), f.message));
            })?;
            Ok(if report.failures.is_empty() { Status::Done } else { Status::Partial })
        }
        Command::Scan { archive, password, limits: l } => {
            let archive = open(&archive)?;
            let password = secret::read(&password, false)?;
            let scanners = system_scanners();
            let options = Options { password, limits: limits(&l), scanners: &scanners };
            let report = analyze(&archive, &options, &ui.control());
            ui.clear_line();
            ui.show(&report, |r| {
                println!("{}", r.label);
                let names: Vec<_> = r.scanners.iter().map(|s| s.name.as_str()).collect();
                let names = if names.is_empty() { "aucun antivirus".into() } else { names.join(", ") };
                println!("  {names} : {} contrôlés, {} non contrôlés", r.scanned, r.not_scanned);
                r.findings.iter().for_each(print_finding);
                if let Some(error) = &r.error {
                    println!("  {error}");
                }
            })?;
            Ok(match report.verdict {
                Verdict::Clean => Status::Done,
                v if v.is_threat() => Status::Threat,
                _ => Status::Partial,
            })
        }
        Command::Convert { archive, output, shape, password, keep_password } => {
            let secret = secret::read(&password, false)?;
            let write = write_options(&output, &shape, secret.clone().filter(|_| keep_password))?;
            let source = open(&archive)?;
            let report = edit::convert(&source, secret.as_deref(), &output, &write, &Limits::default(), &ui.control())?;
            ui.clear_line();
            if secret.is_some() && !keep_password {
                ui.note("la nouvelle archive n'est pas protégée ; ajoutez --keep-password pour garder le mot de passe");
            }
            ui.show(&report, |r| println!("{} fichiers convertis ({})", r.files, size(r.output_bytes)))?;
            Ok(if report.skipped.is_empty() { Status::Done } else { Status::Partial })
        }
        Command::Edit { archive, add, into, remove, rename, accept_losses, shape, password } => {
            let secret = secret::read(&password, false)?;
            let write = write_options(&archive, &shape, secret)?;
            let plan = EditPlan { remove, rename, add, add_into: into, accept_losses };
            let report = edit::edit(&archive, &write, &plan, &Limits::default(), &ui.control())?;
            ui.clear_line();
            ui.show(&report, |r| {
                println!("{} ajoutés, {} retirés, archive de {}", r.added, r.removed, size(r.output_bytes));
            })?;
            Ok(if report.skipped.is_empty() { Status::Done } else { Status::Partial })
        }
        Command::Repair { archive, output } => {
            let source = Source::from_path(&archive)?;
            let guard = Guard::new(Limits::default(), ui.control(), source.len());
            let file = fs::OpenOptions::new().write(true).read(true).create_new(true).open(&output)?;
            let report = match salvage::salvage_zip(&source, Box::new(file), &guard) {
                Ok(report) => report,
                Err(error) => {
                    // Le fichier vient d'être créé ici, vide ou incomplet.
                    let _ = fs::remove_file(&output);
                    return Err(error);
                }
            };
            ui.show(&report, |r| {
                println!("{} fichiers intacts récupérés, {} perdus", r.recovered.len(), r.lost.len());
                r.lost.iter().for_each(|l| println!("  perdu : {}", safe(l)));
            })?;
            kzip_core::motw::copy(&archive, &output);
            Ok(if report.lost.is_empty() { Status::Done } else { Status::Partial })
        }
        Command::Split { file, size } => {
            let parts = split::split(&file, size, false, &ui.control())?;
            ui.show(&parts, |p| p.iter().for_each(|p| println!("{}", p.display())))?;
            Ok(Status::Done)
        }
        Command::Join { first, output } => {
            let bytes = split::join(&first, &output, &ui.control())?;
            ui.show(&bytes, |b| println!("{} écrits dans {}", size(*b), output.display()))?;
            Ok(Status::Done)
        }
        Command::Hash { files, algorithm } => {
            let control = ui.control();
            let digests = files
                .iter()
                .map(|f| Ok((hash::digest(&mut fs::File::open(f)?, algorithm.into(), &control)?, f)))
                .collect::<Result<Vec<_>>>()?;
            // Même présentation que `sha256sum`, pour être relu par lui.
            ui.show(&digests, |d| d.iter().for_each(|(h, f)| println!("{h}  {}", f.display())))?;
            Ok(Status::Done)
        }
        Command::Duplicates { folders } => {
            let groups = duplicates::find(&folders, &ui.control())?;
            ui.show(&groups, |groups| {
                for g in groups {
                    println!("{} × {}", g.files.len(), size(g.size));
                    g.files.iter().for_each(|f| println!("  {}", f.display()));
                }
                let wasted = groups.iter().map(duplicates::DuplicateGroup::wasted).sum();
                println!("{} groupes, {} en double", groups.len(), size(wasted));
            })?;
            Ok(Status::Done)
        }
        Command::Formats => {
            ui.show(&CAPABILITIES, |all| {
                println!("{:<10} {:<5} {:<6} {:<9} {:<10} Déchiffrer", "Format", "Lire", "Créer", "Modifier", "Chiffrer");
                let y = |b| if b { "oui" } else { "—" };
                for c in *all {
                    println!("{:<10} {:<5} {:<6} {:<9} {:<10} {}", c.label, y(c.read), y(c.create), y(c.edit), y(c.encrypt), y(c.decrypt));
                }
            })?;
            Ok(Status::Done)
        }
        Command::Serve { port, root, token } => {
            let generated = token.is_none();
            let token = token.map_or_else(kzip_api::new_token, Ok)?;
            let config = kzip_api::Config { root, ..kzip_api::Config::new(token.clone()) };
            kzip_api::serve(config, port, |address| {
                println!("Service K. Zip : http://{address}/api/v1");
                if generated {
                    println!("Jeton : {token}");
                }
            })?;
            Ok(Status::Done)
        }
    }
}
