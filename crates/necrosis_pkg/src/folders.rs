//! Where the checkouts of a project are.
use std::path::{Path, PathBuf};

use crate::{checkout, git, Find, Result};

/// The two folders that can hold a checkout.
pub(crate) struct Folders {
    /// `pkg` in the cache that all projects share, if there is a cache folder.
    shared: Option<PathBuf>,
    /// Below the `target` of the project.
    own: PathBuf,
}

impl Folders {
    /// The folders for the project in `root`. This makes none of them.
    pub(crate) fn new(find: Find, root: &Path) -> Result<Folders> {
        let cache = find().map_err(|e| e.to_string())?;
        Ok(Folders {
            shared: cache.map(|folder| folder.join("pkg")),
            own: root.join("target/necrosis/pkg"),
        })
    }

    pub(crate) fn own(&self) -> &Path {
        &self.own
    }

    /// The shared folder, made if it is missing, if it seems that it can be
    /// written.
    fn usable(&self) -> Option<&Path> {
        self.shared
            .as_deref()
            .filter(|folder| necrosis_cache::make_folder(folder).is_ok() && writable(folder))
    }

    /// The folder that new checkouts go to first.
    pub(crate) fn preferred(&self) -> &Path {
        self.usable().unwrap_or(&self.own)
    }

    /// A complete checkout of `rev`, from either folder.
    pub(crate) fn find(&self, rev: &str) -> Option<PathBuf> {
        self.shared
            .iter()
            .chain([&self.own])
            .map(|folder| folder.join(rev))
            .find(|path| checkout::complete(path))
    }

    /// A complete checkout of `rev`, fetched if neither folder has one. If that
    /// fails in the shared folder, the project's folder is tried.
    pub(crate) fn fetch(&self, source: &str, rev: &str) -> Result<PathBuf> {
        if let Some(path) = self.find(rev) {
            return Ok(path);
        }
        if let Some(shared) = self.usable() {
            // A full disk, for one, is found only now.
            if let Ok(path) = git::checkout(shared, source, rev) {
                return Ok(path);
            }
        }
        git::checkout(&self.own, source, rev)
    }
}

#[cfg(unix)]
fn writable(folder: &Path) -> bool {
    use rustix::fs::{access, Access};
    access(folder, Access::WRITE_OK | Access::EXEC_OK).is_ok()
}

#[cfg(not(unix))]
fn writable(_: &Path) -> bool {
    true
}
