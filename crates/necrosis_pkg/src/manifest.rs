use semver::{Version, VersionReq};
use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};
use toml_edit::{DocumentMut, Item};

use crate::{error, Result};

#[derive(Clone)]
pub(crate) struct Dependency {
    pub name: String,
    pub source: String,
    pub req: VersionReq,
}

pub(crate) type Dependencies = BTreeMap<String, Dependency>;

pub(crate) fn read(path: &Path) -> Result<DocumentMut> {
    std::fs::read_to_string(path)
        .map_err(|e| error(path, e))?
        .parse()
        .map_err(|e| error(path, e))
}

pub(crate) fn identity(doc: &DocumentMut) -> Result<(Option<&str>, Option<Version>)> {
    let Some(project) = doc.get("project") else {
        return Ok((None, None));
    };
    let table = project.as_table_like().ok_or("[project] must be a table")?;
    let field = |key| {
        table
            .get(key)
            .map(|v| {
                v.as_str()
                    .ok_or_else(|| format!("project.{key} must be a string"))
            })
            .transpose()
    };
    let name = field("name")?;
    if name.is_some_and(str::is_empty) {
        return Err("project.name is empty".into());
    }
    let version = field("version")?
        .map(|s| Version::parse(s).map_err(|e| format!("invalid project.version: {e}")))
        .transpose()?;
    Ok((name, version))
}

fn name_ok(s: &str) -> bool {
    !s.is_empty()
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
}

pub(crate) fn source_name(s: &str) -> Result<String> {
    let name = s
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or("")
        .trim_end_matches(".git");
    name_ok(name)
        .then(|| name.to_owned())
        .ok_or_else(|| format!("invalid dependency name in {s}"))
}

fn path_string(path: &Path) -> Result<String> {
    path.to_str()
        .map(str::to_owned)
        .ok_or_else(|| error(path, "package path requires UTF-8"))
}

pub(crate) fn source(s: &str, base: Option<&Path>) -> Result<String> {
    if let Some(repo) = s.strip_prefix("gh:") {
        let (owner, name) = repo.split_once('/').ok_or("use gh:OWNER/REPO")?;
        if !name_ok(owner) || !name_ok(name.trim_end_matches(".git")) {
            return Err("invalid GitHub repository name".into());
        }
        return Ok(format!(
            "https://github.com/{owner}/{}.git",
            name.trim_end_matches(".git")
        ));
    }
    if s.starts_with("https://") || s.starts_with("ssh://") {
        return Ok(s.into());
    }
    if s.is_empty() || s.starts_with('-') || s.contains("::") {
        return Err(format!("invalid git source {s:?}"));
    }
    let base = base.ok_or_else(|| format!("remote package references local git source {s:?}"))?;
    let s = s.strip_prefix("file://").unwrap_or(s);
    if s.contains("://") {
        return Err(format!("unsupported git source {s:?}"));
    }
    let mut normalized = PathBuf::new();
    for part in base.join(s).components() {
        match part {
            Component::ParentDir => {
                normalized.pop();
            }
            Component::CurDir => (),
            _ => normalized.push(part.as_os_str()),
        }
    }
    path_string(&normalized)
}

pub(crate) fn dependencies(
    doc: &DocumentMut,
    section: &str,
    base: Option<&Path>,
) -> Result<Dependencies> {
    let Some(deps) = doc.get(section) else {
        return Ok(Dependencies::new());
    };
    deps.as_table_like()
        .ok_or_else(|| format!("{section} must be a table"))?
        .iter()
        .map(|(name, item)| {
            if !name_ok(name) {
                return Err(format!("invalid package name {name:?}"));
            }
            let (git, req) = if let Some(req) = item.as_str() {
                (format!("gh:{name}/{name}"), req)
            } else {
                let table = item
                    .as_table_like()
                    .ok_or_else(|| format!("invalid dependency {name}"))?;
                let git = table
                    .get("git")
                    .and_then(Item::as_str)
                    .ok_or_else(|| format!("{name}.git must be a string"))?;
                let version = table
                    .get("version")
                    .map(|v| {
                        v.as_str()
                            .ok_or_else(|| format!("{name}.version must be a string"))
                    })
                    .transpose()?
                    .unwrap_or("*");
                (git.to_owned(), version)
            };
            let req = VersionReq::parse(req)
                .map_err(|e| format!("invalid version requirement for {name}: {e}"))?;
            Ok((
                name.to_owned(),
                Dependency {
                    name: name.to_owned(),
                    source: source(&git, base)?,
                    req,
                },
            ))
        })
        .collect()
}
