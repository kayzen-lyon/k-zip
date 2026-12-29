//! Moteur d'archives de K. Zip.
//!
//! Trois principes tiennent tout le reste :
//!
//! 1. **Un format = un adaptateur** (`formats/`). Un adaptateur liste et lit, il n'écrit
//!    jamais sur le disque.
//! 2. **Une seule porte vers le disque** : `extract`. Elle nettoie les chemins,
//!    compte les octets réellement produits et publie chaque fichier d'un seul geste.
//! 3. **Rien ne part sur le réseau.** Cette bibliothèque n'en a pas la capacité.

pub mod codec;
pub mod control;
pub mod create;
pub mod detect;
pub mod entry;
pub mod error;
pub mod formats;
pub mod inspect;
pub mod limits;
pub mod paths;
pub mod source;
pub mod time;
mod zst;

#[cfg(feature = "native")]
pub mod duplicates;
#[cfg(feature = "native")]
pub mod edit;
#[cfg(feature = "native")]
pub mod extract;
pub mod hash;
#[cfg(feature = "native")]
pub mod inputs;
#[cfg(feature = "native")]
pub mod motw;
pub mod salvage;
#[cfg(feature = "native")]
pub mod split;

mod archive;

pub use archive::{Archive, Failure, TestReport};
pub use control::{CancelToken, Control, Guard, Phase, Progress};
pub use detect::{Codec, Container, Format};
pub use entry::{Entry, EntryKind};
pub use error::{Error, LimitKind, Result};
pub use limits::Limits;
pub use source::Source;
