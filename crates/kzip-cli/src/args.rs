use clap::{Args, Parser, Subcommand, ValueEnum};
use kzip_core::create::ZipMethod;
use kzip_core::extract::{Layout, Overwrite};
use kzip_core::hash::Algorithm;
use std::path::PathBuf;

/// K. Zip : compresser, décompresser et analyser des archives.
#[derive(Parser)]
#[command(name = "kzip", version, about, long_about = None, arg_required_else_help = true)]
pub struct Cli {
    /// Résultat en JSON, pour les scripts
    #[arg(long, global = true)]
    pub json: bool,
    /// N'affiche pas la progression
    #[arg(short, long, global = true)]
    pub quiet: bool,
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Args, Clone, Default)]
pub struct Password {
    /// Demande le mot de passe au clavier, sans l'afficher
    #[arg(short = 'p', long)]
    pub password: bool,
    /// Lit le mot de passe sur l'entrée standard
    #[arg(long, conflicts_with = "password")]
    pub password_stdin: bool,
}

#[derive(Args, Clone)]
pub struct Shape {
    /// Niveau, de 0 (sans compression) à 9 (le plus petit)
    #[arg(short, long, default_value_t = 6, value_parser = clap::value_parser!(u8).range(0..=9))]
    pub level: u8,
    /// Méthode des archives ZIP
    #[arg(long, value_enum, default_value_t = Method::Deflate)]
    pub method: Method,
    /// Chiffre aussi les noms de fichiers (7z)
    #[arg(long)]
    pub hide_names: bool,
    /// Nombre de fils de calcul ; 0 : autant que de cœurs
    #[arg(long, default_value_t = 0)]
    pub threads: u32,
}

#[derive(Subcommand)]
pub enum Command {
    /// Crée une archive ; le format suit l'extension
    #[command(visible_alias = "c")]
    Create {
        archive: PathBuf,
        #[arg(required = true)]
        inputs: Vec<PathBuf>,
        #[command(flatten)]
        shape: Shape,
        #[command(flatten)]
        password: Password,
        /// Motif à écarter, répétable : « *.tmp », « node_modules »
        #[arg(short = 'x', long = "exclude")]
        exclude: Vec<String>,
        /// Découpe en volumes : 700M, 4G…
        #[arg(long, value_parser = parse_size)]
        volumes: Option<u64>,
        /// Relit l'archive avant de la valider
        #[arg(long)]
        verify: bool,
        /// Remplace l'archive si elle existe
        #[arg(long)]
        overwrite: bool,
    },
    /// Extrait une archive, sous contrôle
    #[command(visible_alias = "x")]
    Extract {
        archive: PathBuf,
        /// Dossier de destination
        #[arg(short, long, default_value = ".")]
        output: PathBuf,
        /// N'extrait que ces chemins ; un dossier emporte son contenu
        only: Vec<String>,
        #[command(flatten)]
        password: Password,
        /// Que faire d'un fichier déjà présent
        #[arg(long, value_enum, default_value_t = OnConflict::Rename)]
        if_exists: OnConflict,
        /// Où ranger les fichiers
        #[arg(long, value_enum, default_value_t = Folder::Smart)]
        folder: Folder,
        /// Crée les liens symboliques qui restent dans le dossier
        #[arg(long)]
        links: bool,
        /// N'interroge pas l'antivirus de la machine
        #[arg(long)]
        no_scan: bool,
        #[command(flatten)]
        limits: LimitArgs,
    },
    /// Liste le contenu
    #[command(visible_alias = "l")]
    List {
        archive: PathBuf,
        #[command(flatten)]
        password: Password,
    },
    /// Vérifie l'intégrité, sans rien écrire
    #[command(visible_alias = "t")]
    Test {
        archive: PathBuf,
        #[command(flatten)]
        password: Password,
    },
    /// Analyse la sécurité : structure, contenu, antivirus
    #[command(visible_alias = "s")]
    Scan {
        archive: PathBuf,
        #[command(flatten)]
        password: Password,
        #[command(flatten)]
        limits: LimitArgs,
    },
    /// Convertit une archive dans un autre format
    Convert {
        archive: PathBuf,
        output: PathBuf,
        #[command(flatten)]
        shape: Shape,
        #[command(flatten)]
        password: Password,
        /// Chiffre la nouvelle archive avec le même mot de passe
        #[arg(long)]
        keep_password: bool,
    },
    /// Ajoute, retire ou renomme dans une archive
    Edit {
        archive: PathBuf,
        /// Fichier ou dossier à ajouter
        #[arg(long)]
        add: Vec<PathBuf>,
        /// Dossier de l'archive qui reçoit les ajouts
        #[arg(long, default_value = "")]
        into: String,
        /// Chemin à retirer
        #[arg(long)]
        remove: Vec<String>,
        /// Renommage, sous la forme « ancien=nouveau »
        #[arg(long, value_parser = parse_rename)]
        rename: Vec<(String, String)>,
        /// Accepte de perdre les liens physiques et les entrées piégées
        #[arg(long)]
        accept_losses: bool,
        #[command(flatten)]
        shape: Shape,
        #[command(flatten)]
        password: Password,
    },
    /// Récupère les fichiers intacts d'un ZIP abîmé
    Repair { archive: PathBuf, output: PathBuf },
    /// Découpe un fichier en volumes .001, .002…
    Split {
        file: PathBuf,
        #[arg(value_parser = parse_size)]
        size: u64,
    },
    /// Réassemble des volumes à partir du premier
    Join { first: PathBuf, output: PathBuf },
    /// Calcule l'empreinte de fichiers
    Hash {
        #[arg(required = true)]
        files: Vec<PathBuf>,
        #[arg(short, long, value_enum, default_value_t = HashKind::Sha256)]
        algorithm: HashKind,
    },
    /// Trouve les fichiers identiques, sans rien supprimer
    Duplicates {
        #[arg(required = true)]
        folders: Vec<PathBuf>,
    },
    /// Montre ce que K. Zip sait faire de chaque format
    Formats,
    /// Lance le service local pour d'autres logiciels
    Serve {
        /// Port ; 0 : un port libre
        #[arg(long, default_value_t = 7319)]
        port: u16,
        /// Dossier où l'API a le droit de lire et d'extraire
        #[arg(long)]
        root: Option<PathBuf>,
        /// Jeton d'accès ; tiré au sort s'il manque
        #[arg(long, env = "KZIP_TOKEN", hide_env_values = true)]
        token: Option<String>,
    },
}

#[derive(Args, Clone)]
pub struct LimitArgs {
    /// Plafonds serrés, pour une archive d'origine inconnue
    #[arg(long)]
    pub strict: bool,
    /// Taille décompressée maximale : 500M, 20G…
    #[arg(long, value_parser = parse_size)]
    pub max_size: Option<u64>,
    /// Nombre maximal d'entrées
    #[arg(long)]
    pub max_files: Option<u64>,
    /// Rapport maximal entre taille produite et taille de l'archive
    #[arg(long)]
    pub max_ratio: Option<u64>,
    /// Durée maximale, en secondes
    #[arg(long)]
    pub max_seconds: Option<u64>,
}

/// Déclare un choix de ligne de commande et sa conversion vers le type du moteur.
macro_rules! choice {
    ($name:ident => $target:ty { $($(#[$doc:meta])* $variant:ident => $to:expr),+ $(,)? }) => {
        #[derive(ValueEnum, Clone, Copy)]
        pub enum $name { $($(#[$doc])* $variant),+ }
        impl From<$name> for $target {
            fn from(value: $name) -> Self { match value { $($name::$variant => $to),+ } }
        }
    };
}

choice!(Method => ZipMethod {
    /// Lisible partout
    Deflate => ZipMethod::Deflate,
    /// Plus rapide et plus petit, logiciels récents
    Zstd => ZipMethod::Zstd,
    Bzip2 => ZipMethod::Bzip2,
    Xz => ZipMethod::Xz,
});
choice!(OnConflict => Overwrite {
    /// Garde les deux
    Rename => Overwrite::Rename,
    /// Laisse l'ancien
    Skip => Overwrite::Skip,
    /// Remplace l'ancien
    Replace => Overwrite::Replace,
    /// S'arrête
    Fail => Overwrite::Fail,
});
choice!(Folder => Layout {
    /// Un sous-dossier si l'archive a plusieurs racines
    Smart => Layout::Smart,
    /// Directement dans la destination
    Flat => Layout::Flat,
    /// Toujours un sous-dossier
    Always => Layout::Subfolder,
});
choice!(HashKind => Algorithm {
    Sha256 => Algorithm::Sha256,
    Sha512 => Algorithm::Sha512,
    Blake3 => Algorithm::Blake3,
});

/// « 700M », « 4G », « 1500 » : multiples de 1024.
pub fn parse_size(text: &str) -> Result<u64, String> {
    let text = text.trim().to_ascii_uppercase();
    let text = text.trim_end_matches(['O', 'B']).trim_end_matches('I');
    let (digits, shift) = match text.chars().last() {
        Some('K') => (&text[..text.len() - 1], 10),
        Some('M') => (&text[..text.len() - 1], 20),
        Some('G') => (&text[..text.len() - 1], 30),
        Some('T') => (&text[..text.len() - 1], 40),
        _ => (text, 0),
    };
    let value: u64 = digits.trim().parse().map_err(|_| "taille attendue : 700M, 4G…".to_owned())?;
    value.checked_mul(1 << shift).filter(|v| *v > 0).ok_or_else(|| "taille hors limites".into())
}

fn parse_rename(text: &str) -> Result<(String, String), String> {
    text.split_once('=')
        .filter(|(a, b)| !a.is_empty() && !b.is_empty())
        .map(|(a, b)| (a.to_owned(), b.to_owned()))
        .ok_or_else(|| "forme attendue : ancien=nouveau".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn definition_coherente() {
        Cli::command().debug_assert();
    }

    #[test]
    fn tailles() {
        assert_eq!(parse_size("700M"), Ok(700 << 20));
        assert_eq!(parse_size("4 Go"), Ok(4 << 30));
        assert_eq!(parse_size("2MiB"), Ok(2 << 20));
        assert_eq!(parse_size("1500"), Ok(1500));
        assert!(parse_size("0").is_err());
        assert!(parse_size("beaucoup").is_err());
        assert!(parse_size("99999999999T").is_err());
    }
}
