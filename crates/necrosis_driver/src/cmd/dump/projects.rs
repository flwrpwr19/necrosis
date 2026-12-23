//! The projects that a manifest lists.
//!
//! Each line of a manifest starts a project or adds a tome to it:
//!
//! ```text
//! project NAME
//! tome MODULE PATH
//! package MODULE PATH
//! std NAME PATH
//! ```
//!
//! A `package` tome belongs to a dependency, and a `std` tome comes with the
//! compiler. Tomes are numbered from 0 in each project.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use necrosis_diags::FileId;
use necrosis_resolve::{query::Database, Module, Resolved};

use crate::cmd::{at_path, check::read_source};

pub(super) struct Project {
    pub(super) name: String,
    tomes: Vec<(Module, PathBuf)>,
}

impl Project {
    pub(super) fn resolve(self) -> io::Result<(Vec<Module>, std::sync::Arc<Resolved>)> {
        let mut database = Database::default();
        let mut modules = Vec::with_capacity(self.tomes.len());
        for (module, path) in self.tomes {
            database.set_source(module.file, &read_source(&path)?);
            modules.push(module);
        }
        let resolved = database.resolve(&modules);
        Ok((modules, resolved))
    }
}

pub(super) fn read(manifest: &Path) -> io::Result<Vec<Project>> {
    let text = fs::read_to_string(manifest).map_err(|error| at_path(manifest, &error))?;
    parse(manifest, &text)
}

fn parse(manifest: &Path, text: &str) -> io::Result<Vec<Project>> {
    let mut projects: Vec<Project> = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let malformed = || {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "{}:{}: malformed manifest entry",
                    manifest.display(),
                    index + 1
                ),
            )
        };
        let (kind, rest) = line.split_once(' ').ok_or_else(malformed)?;
        if kind == "project" {
            projects.push(Project {
                name: rest.into(),
                tomes: Vec::new(),
            });
            continue;
        }
        let project = projects.last_mut().ok_or_else(malformed)?;
        let (name, path) = rest.split_once(' ').ok_or_else(malformed)?;
        let file = FileId(u32::try_from(project.tomes.len()).map_err(|_| malformed())?);
        let module = match kind {
            "tome" => Module::new(file, name.split("::")),
            "package" => Module::new(file, name.split("::")).in_package(),
            "std" => Module::bundled_std(file, name),
            _ => return Err(malformed()),
        };
        project.tomes.push((module, path.into()));
    }
    Ok(projects)
}
