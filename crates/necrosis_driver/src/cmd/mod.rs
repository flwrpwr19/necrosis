mod reactivity;
use std::fs;
use std::io::{self, ErrorKind};
use std::path::Path;

pub(crate) mod build;
pub(crate) mod cache;
pub(crate) mod check;
pub(crate) mod culture;
mod doc;
pub(crate) mod dump;
pub(crate) mod lsp;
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

pub(crate) fn format(path: &Path, check: bool) -> io::Result<bool> {
    let changed =
        necrosis_fmt::format_paths(&[path.to_owned()], check).map_err(io::Error::other)?;
    for file in &changed {
        println!("{}", file.display());
    }
    Ok(!check || changed.is_empty())
}

pub(crate) fn document(path: &Path, color: bool, open: bool) -> io::Result<bool> {
    let Some(index) = doc::generate(path, color)? else {
        return Ok(false);
    };
    println!("Documentation written to {}", index.display());
    if open {
        let opener = if cfg!(target_os = "macos") {
            "open"
        } else {
            "xdg-open"
        };
        let status = std::process::Command::new(opener)
            .arg(fs::canonicalize(index)?)
            .status()?;
        return Ok(status.success());
    }
    Ok(true)
}

pub(crate) fn packages(result: Result<Vec<necrosis_pkg::Package>, String>) -> io::Result<bool> {
    let resolved = result.map_err(io::Error::other)?;
    for package in &resolved {
        println!("{} {} ({})", package.name, package.version, package.rev);
    }
    println!("{} dependencies resolved", resolved.len());
    Ok(true)
}
