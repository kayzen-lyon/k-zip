use crate::args::Password;
use kzip_core::{Error, Result};
use std::io::BufRead;

/// Un mot de passe donné en argument serait visible des autres programmes : on ne le
/// lit qu'au clavier, sur l'entrée standard ou dans `KZIP_PASSWORD`.
pub fn read(from: &Password, confirm: bool) -> Result<Option<String>> {
    if from.password_stdin {
        let mut line = String::new();
        std::io::stdin().lock().read_line(&mut line)?;
        return Ok(Some(line.trim_end_matches(['\r', '\n']).to_owned()));
    }
    if !from.password {
        return Ok(std::env::var("KZIP_PASSWORD").ok().filter(|p| !p.is_empty()));
    }
    let first = rpassword::prompt_password("Mot de passe : ")?;
    if confirm && rpassword::prompt_password("Encore une fois : ")? != first {
        return Err(Error::Invalid("les deux mots de passe diffèrent".into()));
    }
    Ok(Some(first))
}
