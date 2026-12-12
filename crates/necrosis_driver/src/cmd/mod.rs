mod reactivity;
use std::fs;
use std::io::{self, ErrorKind};
use std::path::Path;

pub(crate) mod build;
pub(crate) mod check;
pub(crate) mod culture;
mod manifest;
pub(crate) mod native_preview;
pub(crate) mod new;
mod stdlib;
pub(crate) mod watch;
pub(crate) mod web;

pub(crate) fn clean() -> io::Result<()> {
    let path = Path::new("target");
    match fs::remove_dir_all(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        Err(error) => Err(at_path(path, &error)),
    }
}

fn at_path(path: &Path, error: &io::Error) -> io::Error {
    io::Error::new(error.kind(), format!("{}: {error}", path.display()))
}
