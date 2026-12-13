use std::fmt::Write as _;
use std::fs::{self, File};
use std::io::{self, ErrorKind, Write as _};
use std::path::{Path, PathBuf};

use super::at_path;

const HELLO: &str = include_str!("../../../necrosis_syntax/tests/cases/positive/hello.nc");

pub(crate) fn scaffold(path: &Path) -> io::Result<()> {
    let mut created = Scaffold::default();
    match fs::create_dir(path) {
        Ok(()) => created.dirs.push(path.to_owned()),
        Err(error) if error.kind() == ErrorKind::AlreadyExists => {
            let metadata = fs::symlink_metadata(path).map_err(|error| at_path(path, &error))?;
            if !metadata.is_dir() {
                return Err(at_path(path, &error));
            }
            let mut entries = fs::read_dir(path).map_err(|error| at_path(path, &error))?;
            if entries
                .next()
                .transpose()
                .map_err(|error| at_path(path, &error))?
                .is_some()
            {
                return Err(io::Error::new(
                    ErrorKind::AlreadyExists,
                    format!("{} is a non-empty directory", path.display()),
                ));
            }
        }
        Err(error) => return Err(at_path(path, &error)),
    }

    let absolute = fs::canonicalize(path).map_err(|error| at_path(path, &error))?;
    let name = absolute
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| {
            io::Error::new(
                ErrorKind::InvalidInput,
                format!("{}: expected a UTF-8 project name", path.display()),
            )
        })?;
    let manifest = manifest(name);

    // Create the manifest exclusively before creating subdirectories so
    // simultaneous invocations cannot overwrite each other's scaffold.
    created.write(path.join("Necrosis.toml"), &manifest)?;
    for subdir in ["src", "web", "assets", "tests"] {
        let child = path.join(subdir);
        fs::create_dir(&child).map_err(|error| at_path(&child, &error))?;
        created.dirs.push(child);
    }
    created.write(path.join("src/main.nc"), HELLO)?;
    created.write(
        path.join("web/main.nc"),
        include_str!("../../templates/web.nc"),
    )?;
    created.write(path.join("assets/.gitkeep"), "")?;
    created.write(path.join("tests/.gitkeep"), "")?;
    created.complete = true;

    println!("created {}", path.display());
    Ok(())
}

fn manifest(name: &str) -> String {
    let mut quoted = String::new();
    for ch in name.chars() {
        match ch {
            '"' => quoted.push_str("\\\""),
            '\\' => quoted.push_str("\\\\"),
            '\u{0}'..='\u{1f}' | '\u{7f}' => {
                write!(quoted, "\\u{:04X}", u32::from(ch)).unwrap();
            }
            _ => quoted.push(ch),
        }
    }
    format!(
        r#"[project]
name = "{quoted}"
version = "0.1.0"
edition = "2024"
authors = []
description = ""
license = "MIT"

[dependencies]

[dev-dependencies]

[[bin]]
name = "{quoted}"
path = "src/main.nc"

[web]
backend = "dom"
"#
    )
}

#[derive(Default)]
struct Scaffold {
    files: Vec<PathBuf>,
    dirs: Vec<PathBuf>,
    complete: bool,
}

impl Scaffold {
    fn write(&mut self, path: PathBuf, contents: &str) -> io::Result<()> {
        let mut file = File::options()
            .write(true)
            .create_new(true)
            .open(&path)
            .map_err(|error| at_path(&path, &error))?;
        let written = file
            .write_all(contents.as_bytes())
            .map_err(|error| at_path(&path, &error));
        self.files.push(path);
        written
    }
}

impl Drop for Scaffold {
    fn drop(&mut self) {
        if self.complete {
            return;
        }
        for path in self.files.iter().rev() {
            let _ = fs::remove_file(path);
        }
        for path in self.dirs.iter().rev() {
            let _ = fs::remove_dir(path);
        }
    }
}
