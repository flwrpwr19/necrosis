use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use necrosis_codegen::own::Kind;
use necrosis_diags::{Lesion, Renderer, Severity, SourceMap, Span};
use necrosis_resolve::{query::Database, Module};
use necrosis_syntax::parse_tome;

use super::at_path;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode<'a> {
    Syntax,
    Semantic,
    Reactivity,
    Autopsy {
        strict: bool,
    },
    Web,
    Verify {
        integration: bool,
        test: bool,
        link_c: bool,
        entry: Option<&'a Path>,
    },
}

pub(crate) struct Checked {
    pub(crate) success: bool,
    pub(super) project_file_count: usize,
    pub(super) dependency_c_sources: Vec<PathBuf>,
    /// In the order of the files, as `kinds` is.
    pub(super) module_names: Vec<String>,
    pub(super) kinds: Vec<Kind>,
    pub(crate) analysis: Option<(necrosis_check::Analysis, SourceMap)>,
    pub(crate) verified: Option<(necrosis_check::VerifiedProgram, SourceMap)>,
}

pub(crate) fn check(path: &Path, color: bool, mode: Mode<'_>) -> io::Result<Checked> {
    check_with_database(path, color, mode, &mut Database::default())
}

pub(super) fn check_with_database(
    path: &Path,
    color: bool,
    mode: Mode<'_>,
    database: &mut Database,
) -> io::Result<Checked> {
    let files = source_files(path, mode)?;
    if matches!(mode, Mode::Verify { .. } | Mode::Web) && files.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("{}: no Necrosis source files", path.display()),
        ));
    }
    let mut sources = SourceMap::new();
    let mut lesions = Vec::new();
    let mut modules = Vec::new();
    let mut verified = None;
    let mut analysis = None;

    let project_file_count = files.len();
    let mut dependency_c_sources = Vec::new();
    let inputs = module_inputs(path, mode, &files, &mut dependency_c_sources)?;
    for (file, module) in inputs {
        let source = read_source(&file)?;
        let id = sources.add_file(&file.to_string_lossy(), &source);
        if mode == Mode::Syntax {
            lesions.extend(parse_tome(id, &source).lesions);
        } else {
            database.set_source(id, &source);
            let module = Module::new(id, module);
            modules.push(if id.0 as usize >= project_file_count {
                module.in_package()
            } else {
                module
            });
        }
    }

    let mut kinds = vec![Kind::Tome; project_file_count];
    kinds.resize(modules.len(), Kind::Package);
    if !modules.is_empty() {
        super::stdlib::add(&mut sources, database, &mut modules);
        let library = modules[kinds.len()..].iter();
        kinds.extend(library.map(|module| super::stdlib::kind(&module.path)));
    }

    match mode {
        Mode::Syntax => {}
        Mode::Semantic | Mode::Reactivity => {
            let report = if mode == Mode::Reactivity {
                super::reactivity::inspect(database, &modules, &sources)?
            } else {
                necrosis_check::check(database, &modules)
            };
            let deferred_types = report.deferred_types.len();
            let deferred_ownership = report.deferred_ownership.len();
            if deferred_types != 0 || deferred_ownership != 0 {
                eprintln!("note: semantic check incomplete ({deferred_types} deferred type regions, {deferred_ownership} deferred ownership bodies)");
            }
            lesions = report.lesions;
        }
        Mode::Autopsy { strict } => match necrosis_check::analyze(database, &modules) {
            Ok(checked) => {
                lesions = necrosis_lint::inspect(&checked.resolved, strict);
                lesions.extend(checked.report.lesions);
            }
            Err(report) => lesions = report.lesions,
        },
        Mode::Web => match necrosis_check::analyze(database, &modules) {
            Ok(checked) => {
                lesions.clone_from(&checked.report.lesions);
                analysis = Some(checked);
            }
            Err(report) => lesions = report.lesions,
        },
        Mode::Verify { .. } => match necrosis_check::verify(database, &modules) {
            Ok(program) => {
                lesions.clone_from(&program.report().lesions);
                verified = Some(program);
            }
            Err(report) => lesions = verification_lesions(report),
        },
    }

    if !lesions.is_empty() {
        eprintln!("{}", Renderer { color }.render(&sources, &lesions));
    }
    if !matches!(mode, Mode::Verify { .. } | Mode::Web) {
        print_summary(lesions.len(), files.len());
    }

    let (verified, analysis) = if let Some(verified) = verified {
        (Some((verified, sources)), None)
    } else {
        (None, analysis.map(|analysis| (analysis, sources)))
    };
    Ok(Checked {
        dependency_c_sources,
        project_file_count,
        module_names: modules
            .iter()
            .map(|module| module.path.join("::"))
            .collect(),
        kinds,
        success: !lesions
            .iter()
            .any(|lesion| lesion.severity == Severity::Error),
        verified,
        analysis,
    })
}

pub(super) fn read_source(file: &Path) -> io::Result<String> {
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
    Ok(source)
}

fn module_inputs(
    path: &Path,
    mode: Mode<'_>,
    files: &[PathBuf],
    dependency_c_sources: &mut Vec<PathBuf>,
) -> io::Result<Vec<(PathBuf, Vec<String>)>> {
    let mut inputs = files
        .iter()
        .map(|file| Ok((file.clone(), module_path(path, file)?)))
        .collect::<io::Result<Vec<_>>>()?;
    if path.is_dir() && mode != Mode::Syntax && !inputs.is_empty() {
        let packages = if matches!(
            mode,
            Mode::Verify { test: true, .. }
                | Mode::Semantic
                | Mode::Reactivity
                | Mode::Autopsy { .. }
        ) {
            necrosis_pkg::resolve_for_tests(path)
        } else {
            necrosis_pkg::resolve(path)
        }
        .map_err(io::Error::other)?;
        for package in packages {
            if matches!(mode, Mode::Verify { link_c: true, .. }) {
                dependency_c_sources.extend(super::manifest::dependency_c_sources(&package.root)?);
            }
            inputs.extend(package_sources(&package)?);
        }
    }
    Ok(inputs)
}

pub(super) fn package_sources(
    package: &necrosis_pkg::Package,
) -> io::Result<Vec<(PathBuf, Vec<String>)>> {
    let src = package.root.join("src");
    let lib = src.join("lib.nc");
    let prefix = package.name.replace('-', "_");
    source_files(&src, Mode::Syntax)?
        .into_iter()
        .map(|file| {
            let mut module = vec![prefix.clone()];
            if file != lib {
                module.extend(module_path(&package.root, &file)?);
            }
            Ok((file, module))
        })
        .collect()
}

fn verification_lesions(report: necrosis_check::Report) -> Vec<Lesion> {
    if report.has_errors() {
        return report.lesions;
    }
    let mut lesions = report.lesions;
    lesions.extend(
        report
            .deferred_types
            .into_iter()
            .map(|span| incomplete(span, "type")),
    );
    lesions.extend(
        report
            .deferred_ownership
            .into_iter()
            .map(|span| incomplete(span, "ownership")),
    );
    lesions
}

fn print_summary(lesion_count: usize, tome_count: usize) {
    let lesion_label = if lesion_count == 1 {
        "lesion"
    } else {
        "lesions"
    };
    let tome_label = if tome_count == 1 { "tome" } else { "tomes" };
    println!("{lesion_count} {lesion_label}, {tome_count} {tome_label}");
}

fn incomplete(span: Span, stage: &str) -> Lesion {
    Lesion {
        severity: Severity::Error,
        code: "E903".into(),
        span,
        message: format!("{stage} checking is incomplete for this source region"),
        cause: None,
        reckoning: Vec::new(),
        prognosis: None,
    }
}

pub(super) fn module_path(root: &Path, path: &Path) -> io::Result<Vec<String>> {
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

pub(super) fn source_files(path: &Path, mode: Mode<'_>) -> io::Result<Vec<PathBuf>> {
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
    let pending_root = path;
    let src = path.join("src");
    let mut pending = if matches!(mode, Mode::Verify { .. } | Mode::Web) && src.is_dir() {
        let tests = path.join("tests");
        let mut roots = vec![src];
        let web = path.join("web");
        if mode == Mode::Web && web.is_dir() {
            roots.push(web);
        }
        if matches!(
            mode,
            Mode::Verify {
                integration: true,
                ..
            }
        ) && tests.is_dir()
        {
            roots.push(tests);
        }
        roots
    } else {
        vec![path.to_owned()]
    };
    while let Some(dir) = pending.pop() {
        for entry in fs::read_dir(&dir).map_err(|error| at_path(&dir, &error))? {
            let entry = entry.map_err(|error| at_path(&dir, &error))?;
            let path = entry.path();
            // Traversing only real directories avoids loops through symlinks.
            let kind = entry.file_type().map_err(|error| at_path(&path, &error))?;
            if kind.is_dir() {
                if path
                    .file_name()
                    .is_some_and(|name| name == "target" || name == ".git")
                    || (matches!(
                        mode,
                        Mode::Verify {
                            integration: false,
                            ..
                        } | Mode::Web
                    ) && path
                        .strip_prefix(pending_root)
                        .is_ok_and(|relative| relative == Path::new("tests")))
                    || (matches!(mode, Mode::Verify { .. }) && path == pending_root.join("web"))
                {
                    continue;
                }
                pending.push(path);
            } else if kind.is_file() && path.extension().is_some_and(|ext| ext == "nc") {
                files.push(path);
            }
        }
    }
    if let Mode::Verify {
        entry: Some(entry), ..
    } = mode
    {
        if !files.iter().any(|file| file == entry) {
            let canonical = fs::canonicalize(entry).map_err(|error| at_path(entry, &error))?;
            if !files
                .iter()
                .any(|file| fs::canonicalize(file).is_ok_and(|file| file == canonical))
            {
                files.push(entry.to_owned());
            }
        }
    }
    files.sort();
    Ok(files)
}
