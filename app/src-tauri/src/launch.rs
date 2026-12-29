use serde::Serialize;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    Open,
    Extract,
    Compress,
    Scan,
}

/// Ce que l'Explorateur, le Finder ou un raccourci demande au démarrage.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Launch {
    pub action: Action,
    pub paths: Vec<PathBuf>,
}

impl Launch {
    #[cfg(target_os = "macos")]
    pub fn open(paths: Vec<PathBuf>) -> Self {
        Self { action: Action::Open, paths }
    }

    pub fn from_args(args: impl Iterator<Item = String>) -> Option<Self> {
        let mut action = Action::Open;
        let mut paths = Vec::new();
        for arg in args {
            match arg.as_str() {
                "--extraire" => action = Action::Extract,
                "--compresser" => action = Action::Compress,
                "--analyser" => action = Action::Scan,
                _ => paths.extend(Some(PathBuf::from(arg)).filter(|p| p.exists())),
            }
        }
        (!paths.is_empty()).then_some(Self { action, paths })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Option<Launch> {
        Launch::from_args(args.iter().map(|a| (*a).to_owned()))
    }

    #[test]
    fn lit_l_action_et_ignore_les_chemins_absents() {
        let here = env!("CARGO_MANIFEST_DIR");
        let launch = parse(&["--extraire", here, "chemin-absent"]).expect("une demande");
        assert_eq!(launch.action, Action::Extract);
        assert_eq!(launch.paths, [PathBuf::from(here)]);
        assert_eq!(parse(&["--analyser", "chemin-absent"]), None);
    }
}
