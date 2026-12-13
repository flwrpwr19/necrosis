use std::io;
use std::path::{Path, PathBuf};

use necrosis_diags::{FileId, Lesion, SourceMap};
use necrosis_resolve::{query::Database, Module};
use percent_encoding::percent_decode_str;

use super::check::{module_path, read_source, source_files, Mode};

pub(crate) fn serve() -> io::Result<bool> {
    necrosis_lsp::serve(io::stdin().lock(), io::stdout().lock(), diagnostics)
}

fn diagnostics(db: &mut Database, file: FileId, uri: &str) -> Vec<Lesion> {
    let mut sources = SourceMap::new();
    // Reserve the document's ID. Its source already lives in the query database.
    let _ = sources.add_file(uri, "");
    let mut modules = vec![Module::new(file, ["editor"])];
    if let Some(path) = local_path(uri) {
        if let Some(root) = path
            .ancestors()
            .skip(1)
            .find(|dir| dir.join("Necrosis.toml").is_file())
        {
            load_project(db, root, &path, &mut modules, &mut sources);
        }
    }
    super::stdlib::add(&mut sources, db, &mut modules);
    let mut stale = u32::try_from(modules.len()).expect("source count fits in FileId");
    while db.remove_source(FileId(stale)) {
        stale += 1;
    }
    match necrosis_check::analyze(db, &modules) {
        Ok(analysis) => {
            let mut lesions = analysis.report.lesions;
            lesions.extend(necrosis_lint::inspect(&analysis.resolved, false));
            lesions
        }
        Err(report) => report.lesions,
    }
}

fn load_project(
    db: &mut Database,
    root: &Path,
    document: &Path,
    modules: &mut Vec<Module>,
    sources: &mut SourceMap,
) {
    if let Ok(path) = module_path(root, document) {
        modules[0].path = path;
    }
    let mode = if document.starts_with(root.join("tests")) {
        Mode::Verify {
            integration: true,
            test: true,
            entry: None,
        }
    } else if document.starts_with(root.join("web")) {
        Mode::Web
    } else {
        Mode::Verify {
            integration: false,
            test: false,
            entry: None,
        }
    };
    let Ok(files) = source_files(root, mode) else {
        return;
    };
    for path in files.iter().filter(|path| path.as_path() != document) {
        if let (Ok(text), Ok(module)) = (read_source(path), module_path(root, path)) {
            let file = sources.add_file(&path.to_string_lossy(), "");
            db.set_source(file, &text);
            modules.push(Module::new(file, module));
        }
    }
}

fn local_path(uri: &str) -> Option<PathBuf> {
    let path = uri.strip_prefix("file://")?;
    let path = path.strip_prefix("localhost").unwrap_or(path);
    if !path.starts_with('/') {
        return None;
    }
    let decoded = PathBuf::from(percent_decode_str(path).decode_utf8().ok()?.as_ref());
    Some(decoded.canonicalize().unwrap_or(decoded))
}
