use std::ffi::{OsStr, OsString};
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

use toml::Table;

use super::at_path;

#[derive(Default)]
pub(crate) struct Binary {
    pub(crate) name: Option<OsString>,
    pub(crate) source: Option<PathBuf>,
    pub(crate) c_sources: Vec<PathBuf>,
}

pub(crate) fn load(project: &Path, requested: Option<&str>, link_c: bool) -> io::Result<Binary> {
    if !project.is_dir() {
        if requested.is_some() {
            return Err(invalid(project, "--bin requires a project directory"));
        }
        return Ok(Binary::default());
    }
    let (file, manifest) = read(project)?;
    let project_settings = settings(manifest.get("project"), "project", &file)?;
    let name = string(
        project_settings.and_then(|table| table.get("name")),
        "project.name",
        &file,
    )?;
    let mut binaries = Vec::new();
    if let Some(bins) = manifest.get("bin") {
        let bins = bins
            .as_array()
            .ok_or_else(|| invalid(&file, "bin must be an array of tables"))?;
        for bin in bins {
            let table = bin
                .as_table()
                .ok_or_else(|| invalid(&file, "bin must contain only tables"))?;
            binaries.push((
                string(table.get("name"), "bin.name", &file)?,
                string(table.get("path"), "bin.path", &file)?,
            ));
        }
    }
    let project_dir = fs::canonicalize(project).map_err(|error| at_path(project, &error))?;
    let implicit_name = name.or_else(|| project_dir.file_name()?.to_str());
    let selected = if let Some(requested) = requested {
        let mut matches = binaries
            .iter()
            .filter(|(bin, _)| bin.or(implicit_name) == Some(requested));
        let selected = matches.next();
        if matches.next().is_some() {
            return Err(invalid(
                &file,
                format!("duplicate binary target `{requested}`"),
            ));
        }
        if selected.is_none() && !(binaries.is_empty() && implicit_name == Some(requested)) {
            return Err(invalid(
                &file,
                format!("unknown binary target `{requested}`"),
            ));
        }
        selected
    } else {
        name.and_then(|name| binaries.iter().find(|(binary, _)| *binary == Some(name)))
            .or_else(|| binaries.first())
    };
    let name = selected
        .and_then(|(name, _)| *name)
        .or(name)
        .map(|name| {
            if Path::new(name).file_name() == Some(OsStr::new(name)) {
                Ok(OsString::from(name))
            } else {
                Err(invalid(&file, "binary name must be a single filename"))
            }
        })
        .transpose()?;
    let source = selected
        .and_then(|(_, path)| *path)
        .map(|source| source_path(project, &file, source, "nc"))
        .transpose()?;
    let c_sources = if link_c {
        c_sources(project, &file, &manifest)?
    } else {
        Vec::new()
    };
    Ok(Binary {
        name,
        source,
        c_sources,
    })
}

pub(super) fn dependency_c_sources(project: &Path) -> io::Result<Vec<PathBuf>> {
    let (file, manifest) = read(project)?;
    c_sources(project, &file, &manifest)
}

fn c_sources(project: &Path, file: &Path, manifest: &Table) -> io::Result<Vec<PathBuf>> {
    let mut c_sources = Vec::new();
    let native = settings(manifest.get("native"), "native", file)?;
    if let Some(sources) = native.and_then(|native| native.get("sources")) {
        let sources = sources
            .as_array()
            .ok_or_else(|| invalid(file, "native.sources must be an array of .c paths"))?;
        for source in sources {
            let source = source
                .as_str()
                .ok_or_else(|| invalid(file, "native.sources must contain only paths"))?;
            c_sources.push(source_path(project, file, source, "c")?);
        }
    }
    Ok(c_sources)
}

pub(super) fn load_web(root: &Path) -> io::Result<necrosis_web::Options> {
    let (file, manifest) = read(root)?;
    let web = settings(manifest.get("web"), "web", &file)?;
    let media_query_fallback = match web.and_then(|table| table.get("media-query-fallback")) {
        Some(value) => value
            .as_bool()
            .ok_or_else(|| invalid(&file, "web.media-query-fallback must be a boolean"))?,
        None => false,
    };
    Ok(necrosis_web::Options {
        media_query_fallback,
    })
}

fn read(root: &Path) -> io::Result<(PathBuf, Table)> {
    let file = root.join("Necrosis.toml");
    let table = match fs::read_to_string(&file) {
        Ok(text) => text
            .parse::<Table>()
            .map_err(|error| invalid(&file, error))?,
        Err(error) if error.kind() == io::ErrorKind::NotFound => Table::new(),
        Err(error) => return Err(at_path(&file, &error)),
    };
    Ok((file, table))
}

fn source_path(
    project: &Path,
    manifest: &Path,
    source: &str,
    extension: &str,
) -> io::Result<PathBuf> {
    let source = Path::new(source);
    if source
        .components()
        .all(|part| matches!(part, Component::Normal(_) | Component::CurDir))
        && source.extension().is_some_and(|suffix| suffix == extension)
    {
        let source = project.join(source);
        let canonical = fs::canonicalize(&source).map_err(|error| at_path(&source, &error))?;
        let root = fs::canonicalize(project).map_err(|error| at_path(project, &error))?;
        if canonical.starts_with(root)
            && canonical.is_file()
            && canonical
                .extension()
                .is_some_and(|suffix| suffix == extension)
        {
            Ok(source)
        } else {
            Err(invalid(
                manifest,
                format!(
                    "{} must resolve to a .{extension} file in the project",
                    source.display()
                ),
            ))
        }
    } else {
        Err(invalid(
            manifest,
            format!("source path must be a relative .{extension} file within the project"),
        ))
    }
}

fn settings<'a>(
    value: Option<&'a toml::Value>,
    key: &str,
    manifest: &Path,
) -> io::Result<Option<&'a Table>> {
    value
        .map(|value| {
            value
                .as_table()
                .ok_or_else(|| invalid(manifest, format!("{key} must be a table")))
        })
        .transpose()
}

fn string<'a>(
    value: Option<&'a toml::Value>,
    key: &str,
    manifest: &Path,
) -> io::Result<Option<&'a str>> {
    value
        .map(|value| {
            value
                .as_str()
                .ok_or_else(|| invalid(manifest, format!("{key} must be a string")))
        })
        .transpose()
}

fn invalid(file: &Path, reason: impl std::fmt::Display) -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        format!("{}: {reason}", file.display()),
    )
}
