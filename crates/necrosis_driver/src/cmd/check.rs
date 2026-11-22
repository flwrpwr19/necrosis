use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use necrosis_diags::{Renderer, Severity, SourceMap};
use necrosis_syntax::parse_tome;

use super::at_path;

pub(crate) fn check(path: &Path, color: bool) -> io::Result<bool> {
    let files = source_files(path)?;
    let mut sources = SourceMap::new();
    let mut lesions = Vec::new();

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
        lesions.extend(parse_tome(id, &source).lesions);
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
