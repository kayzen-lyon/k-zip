use kzip_core::{CancelToken, Control, Phase, Result};
use serde::Serialize;
use std::io::{IsTerminal, Write};
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[derive(Clone, Copy)]
pub struct Ui {
    pub json: bool,
    pub quiet: bool,
}

impl Ui {
    /// Affiche du JSON, ou laisse `text` écrire la version lisible.
    pub fn show<T: Serialize>(self, value: &T, text: impl FnOnce(&T)) -> Result<()> {
        if self.json {
            let line = serde_json::to_string_pretty(value).map_err(std::io::Error::from)?;
            println!("{line}");
        } else {
            text(value);
        }
        Ok(())
    }

    /// Progression sur la sortie d'erreur, et Ctrl+C relié à l'annulation.
    pub fn control(self) -> Control {
        let token = CancelToken::default();
        let stop = token.clone();
        // Échoue seulement si un gestionnaire existe déjà : Ctrl+C reste alors brutal.
        let _ = ctrlc::set_handler(move || stop.cancel());
        let control = Control::new(token);
        if self.quiet || self.json || !std::io::stderr().is_terminal() {
            return control;
        }
        let last = Mutex::new(Instant::now());
        control.on_progress(move |p| {
            let Ok(mut last) = last.lock() else { return };
            if last.elapsed() < Duration::from_millis(120) {
                return;
            }
            *last = Instant::now();
            let verb = match p.phase {
                Phase::Compressing => "Compression",
                Phase::Extracting => "Extraction",
                Phase::Scanning => "Analyse",
                _ => "Lecture",
            };
            let share = match p.done_bytes.saturating_mul(100).checked_div(p.total_bytes) {
                Some(n) => format!("{:>3} %", n.min(100)),
                None => size(p.done_bytes),
            };
            let name: String = p.current.chars().filter(|c| !c.is_control()).take(50).collect();
            eprint!("\r\x1b[2K{verb} {share}  {name}");
            let _ = std::io::stderr().flush();
        })
    }

    /// Remarque qui ne doit pas se mêler au résultat.
    pub fn note(self, text: &str) {
        if !self.quiet {
            eprintln!("Note : {text}");
        }
    }

    pub fn clear_line(self) {
        if !self.quiet && !self.json && std::io::stderr().is_terminal() {
            eprint!("\r\x1b[2K");
        }
    }
}

pub fn size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["o", "Ko", "Mo", "Go", "To"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} o")
    } else {
        format!("{value:.1} {}", UNITS[unit]).replace('.', ",")
    }
}

/// Rend inoffensif un nom venu d'une archive : il pourrait piloter le terminal.
pub fn safe(name: &str) -> String {
    name.chars()
        .map(|c| if c.is_control() || kzip_core::paths::is_bidi_control(c) { '�' } else { c })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn affichage() {
        assert_eq!(size(12), "12 o");
        assert_eq!(size(1536), "1,5 Ko");
        assert_eq!(safe("a\x1b[2Jb"), "a�[2Jb");
    }
}
