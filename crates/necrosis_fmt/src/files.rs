use std::{
    collections::BTreeMap,
    fs,
    io::Write,
    path::{Path, PathBuf},
};

/// Recursively format `.nc` files, returning changed paths in lexical order.
/// Check mode performs the same comparison without writing files.
/// # Errors
/// Reports path, IO and syntax errors. All inputs are parsed before rewriting.
pub fn format_paths(paths: &[PathBuf], check: bool) -> Result<Vec<PathBuf>, String> {
    let mut files = BTreeMap::new();
    for path in paths {
        collect(path, &mut files, true)?;
    }
    let mut changes = Vec::new();
    for path in files.into_values() {
        let source = fs::read_to_string(&path).map_err(|e| at(&path, e))?;
        let formatted = crate::format_source(&source).map_err(|e| at(&path, e))?;
        if formatted != source {
            changes.push((path, formatted));
        }
    }
    changes.sort_by(|a, b| a.0.cmp(&b.0));
    if !check {
        for (path, formatted) in &changes {
            replace(path, formatted).map_err(|e| at(path, e))?;
        }
    }
    Ok(changes.into_iter().map(|(path, _)| path).collect())
}

fn at(path: &Path, error: impl std::fmt::Display) -> String {
    format!("{}: {error}", path.display())
}

fn collect(
    path: &Path,
    files: &mut BTreeMap<PathBuf, PathBuf>,
    explicit: bool,
) -> Result<(), String> {
    let metadata = fs::symlink_metadata(path).map_err(|e| at(path, e))?;
    if metadata.is_symlink() {
        if explicit {
            return Err(at(path, "cannot format a symbolic link"));
        }
        return Ok(());
    }
    if metadata.is_dir() {
        for entry in fs::read_dir(path).map_err(|e| at(path, e))? {
            let entry = entry.map_err(|e| at(path, e))?;
            if !matches!(
                entry.file_name().to_str(),
                Some(".git" | "target" | ".necrosis")
            ) {
                collect(&entry.path(), files, false)?;
            }
        }
    } else if metadata.is_file() && path.extension().is_some_and(|ext| ext == "nc") {
        let canonical = path.canonicalize().map_err(|e| at(path, e))?;
        files.entry(canonical).or_insert_with(|| path.to_owned());
    } else if explicit {
        return Err(at(path, "expected a .nc file or directory"));
    }
    Ok(())
}

fn replace(path: &Path, formatted: &str) -> std::io::Result<()> {
    let dir = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut temp = tempfile::NamedTempFile::new_in(dir)?;
    temp.write_all(formatted.as_bytes())?;
    temp.as_file()
        .set_permissions(fs::metadata(path)?.permissions())?;
    temp.persist(path)?;
    Ok(())
}
