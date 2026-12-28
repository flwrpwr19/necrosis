use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use semver::Version;
use toml_edit::DocumentMut;

use crate::folders::Folders;
use crate::lock::Pins;
use crate::manifest::{self, Dependency};
use crate::{git, Package, Result};

/// Why there is no solution.
pub(crate) enum Failure {
    /// A locked revision cannot be read. No other release may take its place.
    Locked(String),
    /// Another choice of releases may still work.
    Other(String),
}

impl From<String> for Failure {
    fn from(message: String) -> Failure {
        Failure::Other(message)
    }
}

impl From<Failure> for String {
    fn from(failure: Failure) -> String {
        match failure {
            Failure::Locked(message) | Failure::Other(message) => message,
        }
    }
}

/// A checkout and its manifest.
type Loaded = (PathBuf, DocumentMut);

pub(crate) struct Solver<'a> {
    folders: &'a Folders,
    pins: &'a Pins,
    cached_only: bool,
    releases: BTreeMap<String, Vec<(Version, String)>>,
}

impl<'a> Solver<'a> {
    pub(crate) fn new(folders: &'a Folders, pins: &'a Pins, cached_only: bool) -> Self {
        Self {
            folders,
            pins,
            cached_only,
            releases: BTreeMap::new(),
        }
    }

    pub(crate) fn solve(
        &mut self,
        mut pending: Vec<Dependency>,
        selected: &Pins,
    ) -> std::result::Result<Pins, Failure> {
        let Some(dep) = pending.pop() else {
            return Ok(selected.clone());
        };
        if let Some(pkg) = selected.get(&dep.name) {
            if pkg.git != dep.source
                || !dep
                    .req
                    .matches(&Version::parse(&pkg.version).map_err(|e| e.to_string())?)
            {
                return Err(Failure::Other(format!(
                    "{} requires {} from {}, conflicts with {} from {}",
                    dep.name, dep.req, dep.source, pkg.version, pkg.git
                )));
            }
            return self.solve(pending, selected);
        }

        let mut last_error = None;
        let mut tried = None;
        if let Some(pin) = self.pins.get(&dep.name).filter(|pin| pin.git == dep.source) {
            let version = Version::parse(&pin.version).map_err(|e| e.to_string())?;
            if dep.req.matches(&version) {
                let loaded = self.load(&dep, &pin.rev).map_err(|e| {
                    Failure::Locked(format!(
                        "cannot load the locked {} {version} ({}): {e}",
                        dep.name, pin.rev
                    ))
                })?;
                match self.select(&dep, &version, &pin.rev, loaded, &pending, selected) {
                    Ok(solution) => return Ok(solution),
                    Err(Failure::Other(e)) => last_error = Some(e),
                    Err(locked) => return Err(locked),
                }
                tried = Some(pin.rev.clone());
            }
        }
        if self.cached_only {
            return Err(Failure::Other(last_error.unwrap_or_else(|| {
                format!("no compatible locked revision for {} {}", dep.name, dep.req)
            })));
        }
        if !self.releases.contains_key(&dep.source) {
            let releases = git::releases(self.folders.own(), &dep.source)?;
            self.releases.insert(dep.source.clone(), releases);
        }
        for (version, rev) in self.releases[&dep.source].clone() {
            if !dep.req.matches(&version) || tried.as_ref() == Some(&rev) {
                continue;
            }
            let solution = match self.load(&dep, &rev) {
                Ok(loaded) => self.select(&dep, &version, &rev, loaded, &pending, selected),
                Err(e) => Err(Failure::Other(e)),
            };
            match solution {
                Ok(solution) => return Ok(solution),
                Err(Failure::Other(e)) => last_error = Some(e),
                Err(locked) => return Err(locked),
            }
        }
        Err(Failure::Other(last_error.unwrap_or_else(|| {
            format!(
                "no compatible semver tag for {} {} in {}",
                dep.name, dep.req, dep.source
            )
        })))
    }

    fn load(&self, dep: &Dependency, rev: &str) -> Result<Loaded> {
        let root = if self.cached_only {
            self.folders
                .find(rev)
                .ok_or("it is missing from the package cache")?
        } else {
            self.folders.fetch(&dep.source, rev)?
        };
        let manifest = manifest::read(&root.join("Necrosis.toml"))?;
        Ok((root, manifest))
    }

    fn select(
        &mut self,
        dep: &Dependency,
        version: &Version,
        rev: &str,
        (root, manifest): Loaded,
        pending: &[Dependency],
        selected: &Pins,
    ) -> std::result::Result<Pins, Failure> {
        let (name, declared) = manifest::identity(&manifest)?;
        if name != Some(dep.name.as_str()) || declared.as_ref() != Some(version) {
            return Err(Failure::Other(format!(
                "{} at {rev} must declare project.name = {:?} and project.version = \"{version}\"",
                dep.source, dep.name
            )));
        }
        let mut pending = pending.to_vec();
        let origin = Path::new(&dep.source);
        pending.extend(
            manifest::dependencies(
                &manifest,
                "dependencies",
                origin.is_absolute().then_some(origin),
            )?
            .into_values(),
        );
        let mut selected = selected.clone();
        selected.insert(
            dep.name.clone(),
            Package {
                name: dep.name.clone(),
                version: version.to_string(),
                git: dep.source.clone(),
                rev: rev.into(),
                root,
            },
        );
        self.solve(pending, &selected)
    }
}
