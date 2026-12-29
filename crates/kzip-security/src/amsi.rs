//! AMSI, l'interface antivirus de Windows. K. Zip parle au produit que l'utilisateur a
//! choisi (Kayzen Security, Microsoft Defender…) sans en connaître le code.
#![allow(unsafe_code)]

use crate::scanner::{Outcome, Scanner, ScannerInfo};
use std::ptr;
use std::sync::Mutex;
use windows_sys::Win32::System::Antimalware::{
    AMSI_RESULT_DETECTED, AmsiInitialize, AmsiScanBuffer, AmsiUninitialize, HAMSICONTEXT,
};

/// Plage réservée au blocage par la stratégie de l'administrateur.
const BLOCKED_BY_ADMIN: std::ops::RangeInclusive<i32> = 0x4000..=0x4FFF;

struct Context(HAMSICONTEXT);

// SAFETY: le contexte AMSI est un simple identifiant ; tous ses usages passent par le
// verrou de `Amsi`, donc un seul fil l'utilise à la fois.
unsafe impl Send for Context {}

impl Drop for Context {
    fn drop(&mut self) {
        // SAFETY: le contexte vient d'un `AmsiInitialize` réussi et n'est libéré qu'ici.
        unsafe { AmsiUninitialize(self.0) };
    }
}

pub struct Amsi(Mutex<Context>);

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().filter(|c| *c != 0).chain([0]).collect()
}

impl Amsi {
    pub fn new() -> Option<Self> {
        let mut context: HAMSICONTEXT = ptr::null_mut();
        let name = wide("K. Zip");
        // SAFETY: `name` est terminé par zéro et vit pendant l'appel ; `context` est un
        // emplacement valide.
        let status = unsafe { AmsiInitialize(name.as_ptr(), &raw mut context) };
        (status >= 0 && !context.is_null()).then(|| Self(Mutex::new(Context(context))))
    }
}

impl Scanner for Amsi {
    fn info(&self) -> ScannerInfo {
        ScannerInfo { id: "amsi".into(), name: "Antivirus de Windows".into() }
    }

    fn scan(&self, name: &str, data: &[u8]) -> Outcome {
        let Ok(len) = u32::try_from(data.len()) else {
            return Outcome::Unavailable("fichier trop gros pour l'antivirus".into());
        };
        if len == 0 {
            return Outcome::NothingFound;
        }
        let name = wide(name);
        let mut result = 0;
        let context = self.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        // SAFETY: le contexte est valide tant que le verrou est tenu ; `data` et `name`
        // vivent pendant l'appel et `len` est la taille exacte de `data`. Une session
        // nulle est permise : chaque fichier est indépendant.
        let status = unsafe {
            AmsiScanBuffer(
                context.0,
                data.as_ptr().cast(),
                len,
                name.as_ptr(),
                ptr::null_mut(),
                &raw mut result,
            )
        };
        if status < 0 {
            return Outcome::Unavailable(format!("AMSI a répondu 0x{status:08X}"));
        }
        if result >= AMSI_RESULT_DETECTED {
            return Outcome::Threat("menace signalée par l'antivirus de Windows".into());
        }
        if BLOCKED_BY_ADMIN.contains(&result) {
            return Outcome::Threat("fichier bloqué par l'administrateur".into());
        }
        Outcome::NothingFound
    }
}
