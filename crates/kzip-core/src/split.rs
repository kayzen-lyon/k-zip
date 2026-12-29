//! Découpe en volumes `.001`, `.002`… et réassemblage.

use crate::{Control, Error, Result, Source};
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

const MAX_VOLUMES: u64 = 999;

pub fn volume_path(base: &Path, number: u64) -> PathBuf {
    let mut name = base.file_name().unwrap_or_default().to_owned();
    name.push(format!(".{number:03}"));
    base.with_file_name(name)
}

/// Découpe `path` à côté de lui-même.
pub fn split(path: &Path, volume: u64, overwrite: bool, control: &Control) -> Result<Vec<PathBuf>> {
    split_as(path, path, volume, overwrite, control)
}

pub(crate) fn split_as(
    source: &Path,
    base: &Path,
    volume: u64,
    overwrite: bool,
    control: &Control,
) -> Result<Vec<PathBuf>> {
    if volume == 0 {
        return Err(Error::Invalid("la taille d'un volume doit être positive".into()));
    }
    let count = fs::metadata(source)?.len().div_ceil(volume);
    if count > MAX_VOLUMES {
        return Err(Error::Invalid(format!("{count} volumes : le maximum est {MAX_VOLUMES}")));
    }
    let mut input = fs::File::open(source)?;
    let mut outputs = Vec::new();
    let result = (1..=count).try_for_each(|number| {
        let path = volume_path(base, number);
        let mut options = fs::OpenOptions::new();
        options.write(true).create(true).truncate(true).create_new(!overwrite);
        let mut out = options.open(&path).map_err(|e| match e.kind() {
            io::ErrorKind::AlreadyExists => Error::AlreadyExists(path.display().to_string()),
            _ => e.into(),
        })?;
        outputs.push(path);
        copy_exact(&mut input, &mut out, volume, control)
    });
    if let Err(error) = result {
        for path in &outputs {
            let _ = fs::remove_file(path);
        }
        return Err(error);
    }
    Ok(outputs)
}

fn copy_exact(input: &mut fs::File, out: &mut fs::File, volume: u64, control: &Control) -> Result<()> {
    let mut left = volume;
    while left > 0 {
        control.check()?;
        let step = left.min(8 * 1024 * 1024);
        let n = io::copy(&mut input.take(step), out)?;
        left -= n;
        if n < step {
            break;
        }
    }
    Ok(out.flush()?)
}

/// Réassemble un jeu de volumes à partir du premier.
pub fn join(first: &Path, destination: &Path, control: &Control) -> Result<u64> {
    let source = Source::from_path(first)?;
    let mut input = source.open()?;
    let mut temp = crate::inputs::temp_beside(destination)?;
    let mut done = 0;
    loop {
        control.check()?;
        let n = io::copy(&mut (&mut input).take(8 * 1024 * 1024), temp.as_file_mut())?;
        if n == 0 {
            break;
        }
        done += n;
    }
    crate::inputs::persist(temp, destination, false)?;
    crate::motw::copy(first, destination);
    Ok(done)
}
