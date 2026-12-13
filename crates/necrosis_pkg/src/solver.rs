use std::collections::BTreeMap;
use std::path::Path;

use semver::Version;

use crate::lock::Pins;
use crate::manifest::{self, Dependency};
use crate::{git, Package, Result};

pub(crate) struct Solver<'a> {
    cache: &'a Path,
    pins: &'a Pins,
    cached_only: bool,
    releases: BTreeMap<String, Vec<(Version, String)>>,
}

impl<'a> Solver<'a> {
    pub(crate) fn new(cache: &'a Path, pins: &'a Pins, cached_only: bool) -> Self {
        Self {
            cache,
            pins,
            cached_only,
            releases: BTreeMap::new(),
        }
    }

    pub(crate) fn solve(&mut self, mut pending: Vec<Dependency>, selected: &Pins) -> Result<Pins> {
        let Some(dep) = pending.pop() else {
            return Ok(selected.clone());
        };
        if let Some(pkg) = selected.get(&dep.name) {
            if pkg.git != dep.source
                || !dep
                    .req
                    .matches(&Version::parse(&pkg.version).map_err(|e| e.to_string())?)
            {
                return Err(format!(
                    "{} requires {} from {}, conflicts with {} from {}",
                    dep.name, dep.req, dep.source, pkg.version, pkg.git
                ));
            }
            return self.solve(pending, selected);
        }

        let mut last_error = None;
        let mut tried = None;
        if let Some(pin) = self.pins.get(&dep.name).filter(|pin| pin.git == dep.source) {
            let version = Version::parse(&pin.version).map_err(|e| e.to_string())?;
            if dep.req.matches(&version) {
                match self.select(&dep, &version, &pin.rev, &pending, selected) {
                    Ok(solution) => return Ok(solution),
                    Err(e) => last_error = Some(e),
                }
                tried = Some(pin.rev.clone());
            }
        }
        if self.cached_only {
            return Err(last_error.unwrap_or_else(|| {
                format!("no compatible locked revision for {} {}", dep.name, dep.req)
            }));
        }
        if !self.releases.contains_key(&dep.source) {
            let releases = git::releases(self.cache, &dep.source)?;
            self.releases.insert(dep.source.clone(), releases);
        }
        for (version, rev) in self.releases[&dep.source].clone() {
            if !dep.req.matches(&version) || tried.as_ref() == Some(&rev) {
                continue;
            }
            match self.select(&dep, &version, &rev, &pending, selected) {
                Ok(solution) => return Ok(solution),
                Err(e) => last_error = Some(e),
            }
        }
        Err(last_error.unwrap_or_else(|| {
            format!(
                "no compatible semver tag for {} {} in {}",
                dep.name, dep.req, dep.source
            )
        }))
    }

    fn select(
        &mut self,
        dep: &Dependency,
        version: &Version,
        rev: &str,
        pending: &[Dependency],
        selected: &Pins,
    ) -> Result<Pins> {
        let root = if self.cached_only {
            let root = self.cache.join(rev);
            if !root.is_dir() {
                return Err(format!(
                    "{} {version} ({rev}) is missing from the package cache",
                    dep.name
                ));
            }
            root
        } else {
            git::checkout(self.cache, &dep.source, rev)?
        };
        let manifest = manifest::read(&root.join("Necrosis.toml"))?;
        let (name, declared) = manifest::identity(&manifest)?;
        if name != Some(dep.name.as_str()) || declared.as_ref() != Some(version) {
            return Err(format!(
                "{} at {rev} must declare project.name = {:?} and project.version = \"{version}\"",
                dep.source, dep.name
            ));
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
