//! Git-based dependency resolution for Necrosis projects.
mod git;
mod lock;
mod manifest;
mod solver;

use std::fmt::Display;
use std::fs;
use std::path::{Path, PathBuf};

use lock::Pins;
use semver::VersionReq;
use toml_edit::{DocumentMut, InlineTable, Item, Table, Value};

type Result<T> = std::result::Result<T, String>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Package {
    pub name: String,
    pub version: String,
    pub git: String,
    pub rev: String,
    pub root: PathBuf,
}

fn error(path: &Path, e: impl Display) -> String {
    format!("{}: {e}", path.display())
}

enum Operation<'a> {
    Resolve {
        dev: bool,
    },
    Add {
        source: &'a str,
        req: Option<&'a str>,
    },
    Remove(&'a str),
    Update,
}

/// Add a direct dependency. Without a requirement, use the selected release's caret range.
///
/// # Errors
/// Returns manifest, Git and version-resolution errors.
pub fn add(root: &Path, source: &str, requirement: Option<&str>) -> Result<Vec<Package>> {
    project(
        root,
        &Operation::Add {
            source,
            req: requirement,
        },
    )
}

/// Remove a named direct dependency.
///
/// # Errors
/// Returns an error if the dependency is absent or the remaining graph cannot resolve.
pub fn remove(root: &Path, name: &str) -> Result<Vec<Package>> {
    project(root, &Operation::Remove(name))
}

/// Select the newest mutually compatible releases.
///
/// # Errors
/// Returns manifest, Git and version-resolution errors.
pub fn update(root: &Path) -> Result<Vec<Package>> {
    project(root, &Operation::Update)
}

/// Resolve runtime dependencies, preferring compatible locked revisions.
///
/// # Errors
/// Returns manifest, Git and version-resolution errors.
pub fn resolve(root: &Path) -> Result<Vec<Package>> {
    project(root, &Operation::Resolve { dev: false })
}

/// Resolve the runtime and development dependencies of the root project.
///
/// # Errors
/// Returns manifest, Git and version-resolution errors.
pub fn resolve_for_tests(root: &Path) -> Result<Vec<Package>> {
    project(root, &Operation::Resolve { dev: true })
}

/// Read the cached dependency graph for the current manifest and lockfile.
/// This never runs Git, creates cache entries, or updates the lockfile.
///
/// # Errors
/// Reports invalid manifests, incompatible pins, and missing cached packages.
pub fn resolve_cached(root: &Path, include_dev: bool) -> Result<Vec<Package>> {
    let root = fs::canonicalize(root).map_err(|e| error(root, e))?;
    let file = root.join("Necrosis.toml");
    if !file.try_exists().map_err(|e| error(&file, e))? {
        return Ok(Vec::new());
    }
    let doc = manifest::read(&file)?;
    manifest::identity(&doc)?;
    let mut pending: Vec<_> = manifest::dependencies(&doc, "dependencies", Some(&root))?
        .into_values()
        .collect();
    if include_dev {
        pending
            .extend(manifest::dependencies(&doc, "dev-dependencies", Some(&root))?.into_values());
    }
    if pending.is_empty() {
        return Ok(Vec::new());
    }
    let cache = root.join("target/necrosis/pkg");
    let pins = lock::read(&root.join("Necrosis.lock"), &cache)?;
    let selected = solver::Solver::new(&cache, &pins, true).solve(pending, &Pins::new())?;
    Ok(selected.into_values().collect())
}

fn add_entry(doc: &mut DocumentMut, name: &str, source: &str, req: &str) -> Result<()> {
    VersionReq::parse(req).map_err(|e| format!("invalid version requirement: {e}"))?;
    let deps = doc
        .entry("dependencies")
        .or_insert(Item::Table(Table::new()))
        .as_table_like_mut()
        .ok_or("dependencies must be a table")?;
    let mut entry = InlineTable::new();
    entry.insert("git", Value::from(source));
    entry.insert("version", Value::from(req));
    deps.insert(name, Item::Value(Value::InlineTable(entry)));
    Ok(())
}

fn project(root: &Path, op: &Operation) -> Result<Vec<Package>> {
    let root = fs::canonicalize(root).map_err(|e| error(root, e))?;
    let file = root.join("Necrosis.toml");
    if matches!(op, Operation::Resolve { .. }) && !file.try_exists().map_err(|e| error(&file, e))? {
        return Ok(Vec::new());
    }
    let lockfile = root.join("Necrosis.lock");
    if matches!(op, Operation::Resolve { .. })
        && !lockfile.try_exists().map_err(|e| error(&lockfile, e))?
    {
        let doc = manifest::read(&file)?;
        manifest::identity(&doc)?;
        if manifest::dependencies(&doc, "dependencies", Some(&root))?.is_empty()
            && manifest::dependencies(&doc, "dev-dependencies", Some(&root))?.is_empty()
        {
            return Ok(Vec::new());
        }
    }
    let cache = root.join("target/necrosis/pkg");
    fs::create_dir_all(&cache).map_err(|e| error(&cache, e))?;
    let _guard = lock::acquire(&cache.join("resolution.lock"))?;
    let mut doc = manifest::read(&file)?;
    manifest::identity(&doc)?;
    let mut default_req = None;
    match op {
        Operation::Add { source, req } => {
            let git = manifest::source(source, Some(&root))?;
            let name = manifest::source_name(&git)?;
            add_entry(&mut doc, &name, source, req.unwrap_or("*"))?;
            if req.is_none() {
                default_req = Some((name, *source));
            }
        }
        Operation::Remove(name) => {
            let mut found = false;
            for section in ["dependencies", "dev-dependencies"] {
                if let Some(deps) = doc.get_mut(section) {
                    found |= deps
                        .as_table_like_mut()
                        .ok_or_else(|| format!("{section} must be a table"))?
                        .remove(name)
                        .is_some();
                }
            }
            if !found {
                return Err(format!("no direct dependency named {name}"));
            }
        }
        _ => (),
    }

    let mut pending: Vec<_> = manifest::dependencies(&doc, "dependencies", Some(&root))?
        .into_values()
        .collect();
    let dev = manifest::dependencies(&doc, "dev-dependencies", Some(&root))?;
    let preserve_dev = matches!(op, Operation::Resolve { dev: false }) && !dev.is_empty();
    if !preserve_dev {
        pending.extend(dev.into_values());
    }
    let mut previous = lock::read(&lockfile, &cache)?;
    if matches!(op, Operation::Update) {
        previous.clear();
    }
    let selected = solver::Solver::new(&cache, &previous, false).solve(pending, &Pins::new())?;
    if let Some((name, source)) = default_req {
        add_entry(&mut doc, &name, source, &selected[&name].version)?;
    }
    let manifest_edit = if matches!(op, Operation::Add { .. } | Operation::Remove(_)) {
        Some(lock::Edit::prepare(&file, &doc.to_string())?)
    } else {
        None
    };
    if !preserve_dev {
        previous.clear();
    }
    previous.extend(selected.clone());
    // Publish the derived lock first. After interruption the existing manifest
    // remains authoritative and resolution rechecks every source and range.
    lock::Edit::prepare(&lockfile, &lock::render(&root, &previous))?.publish()?;
    if let Some(edit) = manifest_edit {
        edit.publish()?;
    }
    Ok(selected.into_values().collect())
}
