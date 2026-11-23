use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use necrosis_diags::{Renderer, Severity, SourceMap};
use necrosis_resolve::{query::Database, Module};
use necrosis_syntax::parse_tome;

use super::at_path;

pub(crate) fn check(path: &Path, color: bool, syntax_only: bool) -> io::Result<bool> {
    let files = source_files(path)?;
    let mut sources = SourceMap::new();
    let mut lesions = Vec::new();
    let mut database = Database::default();
    let mut modules = Vec::new();

    for file in &files {
        let source = fs::read_to_string(file).map_err(|error| at_path(file, &error))?;
        if u32::try_from(source.len()).is_err() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "{} exceeds the compiler's source size limit",
                    file.display()
                ),
            ));
        }
        let id = sources.add_file(&file.to_string_lossy(), &source);
        if syntax_only {
            lesions.extend(parse_tome(id, &source).lesions);
        } else {
            let path = module_path(path, file)?;
            database.set_source(id, &source);
            modules.push(Module::new(id, path));
        }
    }

    if !syntax_only {
        let report = necrosis_check::check(&mut database, &modules);
        let deferred_types = report.deferred_types.len();
        let deferred_ownership = report.deferred_ownership.len();
        if deferred_types != 0 || deferred_ownership != 0 {
            eprintln!("note: semantic check incomplete ({deferred_types} deferred type regions, {deferred_ownership} deferred ownership bodies)");
        }
        lesions = report.lesions;
    }

    if !lesions.is_empty() {
        eprintln!("{}", Renderer { color }.render(&sources, &lesions));
    }
    let lesion_count = lesions.len();
    let tome_count = files.len();
    let lesion_label = if lesion_count == 1 {
        "lesion"
    } else {
        "lesions"
    };
    let tome_label = if tome_count == 1 { "tome" } else { "tomes" };
    println!("{lesion_count} {lesion_label}, {tome_count} {tome_label}");

    Ok(!lesions
        .iter()
        .any(|lesion| lesion.severity == Severity::Error))
}

fn module_path(root: &Path, path: &Path) -> io::Result<Vec<String>> {
    let relative = path.strip_prefix(root).unwrap_or(path);
    let relative = if relative.as_os_str().is_empty() {
        Path::new(path.file_name().unwrap_or_default())
    } else {
        relative.strip_prefix("src").unwrap_or(relative)
    };
    let relative = relative.with_extension("");
    relative
        .iter()
        .map(|part| {
            part.to_str().map(str::to_owned).ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("{} has a non-UTF-8 module path", path.display()),
                )
            })
        })
        .collect()
}

fn source_files(path: &Path) -> io::Result<Vec<PathBuf>> {
    let metadata = fs::metadata(path).map_err(|error| at_path(path, &error))?;
    if metadata.is_file() {
        return Ok(vec![path.to_owned()]);
    }
    if !metadata.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("{}: expected a file or directory", path.display()),
        ));
    }

    let mut files = Vec::new();
    let mut pending = vec![path.to_owned()];
    while let Some(dir) = pending.pop() {
        for entry in fs::read_dir(&dir).map_err(|error| at_path(&dir, &error))? {
            let entry = entry.map_err(|error| at_path(&dir, &error))?;
            let path = entry.path();
            // Traversing only real directories avoids loops through symlinks.
            let kind = entry.file_type().map_err(|error| at_path(&path, &error))?;
            if kind.is_dir() {
                pending.push(path);
            } else if kind.is_file() && path.extension().is_some_and(|ext| ext == "nc") {
                files.push(path);
            }
        }
    }
    files.sort();
    Ok(files)
}
