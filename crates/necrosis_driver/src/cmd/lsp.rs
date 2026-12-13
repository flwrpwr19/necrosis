use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Path, PathBuf};

use necrosis_diags::{FileId, Lesion, Severity, SourceMap, Span};
use necrosis_lsp::{Buffer, Diagnostics};
use necrosis_resolve::{query::Database, Module};
use percent_encoding::percent_decode_str;

use super::check::{module_path, package_sources, read_source, source_files, Mode};

pub(crate) fn serve() -> io::Result<bool> {
    let mut workspace = Workspace::default();
    necrosis_lsp::serve(io::stdin().lock(), io::stdout().lock(), |uri, buffers| {
        workspace.refresh(uri, buffers)
    })
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Target {
    Native,
    Test,
    Web,
}

impl Target {
    fn mode(self) -> Mode<'static> {
        match self {
            Self::Native | Self::Test => Mode::Verify {
                integration: self == Self::Test,
                test: self == Self::Test,
                entry: None,
            },
            Self::Web => Mode::Web,
        }
    }
}

#[derive(PartialEq, Eq)]
enum Scope<'a> {
    Standalone(&'a str),
    Project(&'a Path),
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Context {
    Standalone(String),
    Project(PathBuf, Target),
}

impl Context {
    fn classify(uri: &str, path: Option<&Path>) -> Self {
        if let Some(path) = path {
            if let Some(root) = path
                .ancestors()
                .skip(1)
                .find(|dir| dir.join("Necrosis.toml").is_file())
            {
                let target = if path.starts_with(root.join("tests")) {
                    Target::Test
                } else if path.starts_with(root.join("web")) {
                    Target::Web
                } else {
                    Target::Native
                };
                return Self::Project(root.to_owned(), target);
            }
        }
        Self::Standalone(uri.to_owned())
    }

    fn scope(&self) -> Scope<'_> {
        match self {
            Self::Standalone(uri) => Scope::Standalone(uri),
            Self::Project(root, _) => Scope::Project(root),
        }
    }
}

struct OpenFile<'a> {
    uri: &'a str,
    text: &'a str,
    path: Option<PathBuf>,
    context: Context,
}

impl OpenFile<'_> {
    fn targets(&self, target: Target) -> bool {
        matches!(self.context, Context::Project(_, file_target) if file_target == target)
    }
}

#[derive(Default)]
struct Workspace {
    databases: BTreeMap<Context, Database>,
}

impl Workspace {
    fn refresh(&mut self, uri: &str, buffers: &[Buffer<'_>]) -> Vec<Diagnostics> {
        let files: Vec<_> = buffers
            .iter()
            .map(|buffer| {
                let path = local_path(buffer.uri);
                OpenFile {
                    uri: buffer.uri,
                    text: buffer.text,
                    context: Context::classify(buffer.uri, path.as_deref()),
                    path,
                }
            })
            .collect();
        let contexts: BTreeSet<_> = files.iter().map(|file| &file.context).collect();
        self.databases
            .retain(|context, _| contexts.contains(context));
        let changed = Context::classify(uri, local_path(uri).as_deref());
        let mut reports = Vec::new();
        for context in contexts
            .into_iter()
            .filter(|context| context.scope() == changed.scope())
        {
            let db = self.databases.entry(context.clone()).or_default();
            let mut sources = SourceMap::new();
            let (mut modules, open) = match context {
                Context::Project(root, target) => {
                    load_project(db, root, *target, &files, &mut sources)
                }
                Context::Standalone(_) => {
                    let Some(file) = files.iter().find(|file| &file.context == context) else {
                        continue;
                    };
                    let id = add_source(db, &mut sources, file.uri, file.text);
                    (vec![Module::new(id, ["editor"])], vec![(id, file.uri)])
                }
            };
            let package_error = if let Context::Project(root, target) = context {
                load_packages(db, &mut sources, &mut modules, root, *target).err()
            } else {
                None
            };
            let lesions = diagnose(db, &mut sources, modules);
            let mut by_file: BTreeMap<_, Vec<_>> = BTreeMap::new();
            for lesion in lesions {
                by_file.entry(lesion.span.file.0).or_default().push(lesion);
            }
            reports.extend(open.into_iter().map(|(file, uri)| {
                let mut lesions = by_file.remove(&file.0).unwrap_or_default();
                if let Some(error) = &package_error {
                    lesions.push(Lesion {
                        code: "W8101".into(),
                        severity: Severity::Warning,
                        span: Span {
                            file,
                            start: 0,
                            end: 0,
                        },
                        message: format!("editor package graph is incomplete: {error}"),
                        prognosis: Some(
                            "run necrosis check in the project to refresh the package cache".into(),
                        ),
                        cause: None,
                        reckoning: Vec::new(),
                    });
                }
                Diagnostics {
                    uri: uri.to_owned(),
                    file,
                    lesions,
                }
            }));
        }
        reports
    }
}

fn load_project<'a>(
    db: &mut Database,
    root: &Path,
    target: Target,
    files: &'a [OpenFile<'_>],
    sources: &mut SourceMap,
) -> (Vec<Module>, Vec<(FileId, &'a str)>) {
    let mut inputs: BTreeMap<_, _> = source_files(root, target.mode())
        .unwrap_or_default()
        .into_iter()
        .map(|path| (path, None))
        .collect();
    let src = root.join("src");
    for file in files
        .iter()
        .filter(|file| file.context.scope() == Scope::Project(root))
    {
        if let Some(path) = &file.path {
            if file.targets(target) || inputs.contains_key(path) || path.starts_with(&src) {
                inputs.insert(path.clone(), Some(file));
            }
        }
    }
    let mut modules = Vec::new();
    let mut open = Vec::new();
    for (path, overlay) in inputs {
        let Ok(module) = module_path(root, &path) else {
            continue;
        };
        let id = if let Some(overlay) = overlay {
            let id = add_source(db, sources, overlay.uri, overlay.text);
            if overlay.targets(target) {
                open.push((id, overlay.uri));
            }
            id
        } else if let Ok(text) = read_source(&path) {
            add_source(db, sources, &path.to_string_lossy(), &text)
        } else {
            continue;
        };
        modules.push(Module::new(id, module));
    }
    (modules, open)
}

fn load_packages(
    db: &mut Database,
    sources: &mut SourceMap,
    modules: &mut Vec<Module>,
    root: &Path,
    target: Target,
) -> io::Result<()> {
    let packages =
        necrosis_pkg::resolve_cached(root, target == Target::Test).map_err(io::Error::other)?;
    for package in packages {
        for (path, module) in package_sources(&package)? {
            let text = read_source(&path)?;
            let id = add_source(db, sources, &path.to_string_lossy(), &text);
            modules.push(Module::new(id, module).in_package());
        }
    }
    Ok(())
}

fn add_source(db: &mut Database, sources: &mut SourceMap, name: &str, text: &str) -> FileId {
    // The query database owns the text. The map allocates the IDs used by std.
    let file = sources.add_file(name, "");
    db.set_source(file, text);
    file
}

fn diagnose(db: &mut Database, sources: &mut SourceMap, mut modules: Vec<Module>) -> Vec<Lesion> {
    super::stdlib::add(sources, db, &mut modules);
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

fn local_path(uri: &str) -> Option<PathBuf> {
    let path = uri.strip_prefix("file://")?;
    let path = path.strip_prefix("localhost").unwrap_or(path);
    if !path.starts_with('/') {
        return None;
    }
    let decoded = PathBuf::from(percent_decode_str(path).decode_utf8().ok()?.as_ref());
    for ancestor in decoded.ancestors() {
        if let (Ok(root), Ok(suffix)) = (ancestor.canonicalize(), decoded.strip_prefix(ancestor)) {
            // New unsaved files cannot be canonicalized yet. Resolve their
            // existing parents so a symlinked project has one workspace.
            return Some(root.join(suffix));
        }
    }
    Some(decoded)
}
