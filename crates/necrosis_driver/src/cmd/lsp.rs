mod completion;
mod hover;
mod navigation;
mod quick_fix;
mod rename;

use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Path, PathBuf};

use necrosis_diags::{FileId, Lesion, Severity, SourceMap, Span};
use necrosis_infer::BindingTypes;
use necrosis_lsp::{
    Analysis, Buffer, Completion, Diagnostics, Hover, Location, QuickFix, RenameFile,
};
use necrosis_resolve::{query::Database, Module};
use percent_encoding::{percent_decode_str, utf8_percent_encode, AsciiSet, NON_ALPHANUMERIC};

use super::check::{module_path, package_sources, read_source, source_files, Mode};

pub(crate) fn serve() -> io::Result<bool> {
    necrosis_lsp::serve(
        io::stdin().lock(),
        io::stdout().lock(),
        Workspace::default(),
    )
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
                link_c: true,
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
    projects: BTreeMap<Context, Project>,
}

#[derive(Default)]
struct Project {
    db: Database,
    sources: SourceMap,
    modules: Vec<Module>,
    binding_types: Option<BindingTypes>,
    action_diagnostics: BTreeMap<u32, Vec<Lesion>>,
    open: BTreeMap<String, FileId>,
}

impl Project {
    fn location(&self, span: Span) -> Option<Location<'_>> {
        let name = self.sources.name(span.file);
        if name.starts_with('<') {
            // Bundled sources have no editor-visible file URI.
            return None;
        }
        let uri = if name.starts_with('/') {
            file_uri(name)
        } else {
            name.to_owned()
        };
        Some(Location {
            uri,
            span,
            text: self.db.source(span.file)?,
        })
    }
}

impl Workspace {
    fn open_project(&mut self, uri: &str) -> Option<(&mut Project, FileId)> {
        let context = Context::classify(uri, local_path(uri).as_deref());
        let project = self.projects.get_mut(&context)?;
        let file = *project.open.get(uri)?;
        Some((project, file))
    }
}

impl Analysis for Workspace {
    fn refresh(&mut self, uri: &str, buffers: &[Buffer<'_>]) -> Vec<Diagnostics> {
        let files = open_files(buffers);
        let contexts: BTreeSet<_> = files.iter().map(|file| &file.context).collect();
        self.projects
            .retain(|context, _| contexts.contains(context));
        let changed = Context::classify(uri, local_path(uri).as_deref());
        let mut reports = Vec::new();
        for context in contexts
            .into_iter()
            .filter(|context| context.scope() == changed.scope())
        {
            let project = self.projects.entry(context.clone()).or_default();
            let db = &mut project.db;
            let mut sources = SourceMap::new();
            let (mut modules, open) = match context {
                Context::Project(root, target) => {
                    let loaded = load_project(db, root, *target, &files, &mut sources);
                    (loaded.modules, loaded.open)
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
            super::stdlib::add(&mut sources, db, &mut modules);
            let (lesions, binding_types) = diagnose(db, &modules);
            project.binding_types = binding_types;
            project.sources = sources;
            project.modules = modules;
            project.open = open
                .iter()
                .map(|(file, uri)| ((*uri).to_owned(), *file))
                .collect();
            let mut by_file: BTreeMap<_, Vec<_>> = BTreeMap::new();
            project.action_diagnostics.clear();
            for lesion in lesions {
                let file = lesion.span.file.0;
                if lesion.severity == Severity::Error || lesion.code == "W8001" {
                    project
                        .action_diagnostics
                        .entry(file)
                        .or_default()
                        .push(lesion.clone());
                }
                by_file.entry(file).or_default().push(lesion);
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
    fn definition(&mut self, uri: &str, offset: u32) -> Option<Location<'_>> {
        let (project, file) = self.open_project(uri)?;
        // Resolution reuses a checked snapshot. If syntax checking stopped
        // early, it still provides references from the well-formed tomes.
        let resolved = project.db.resolve(&project.modules);
        let span = navigation::definition(&project.db, &resolved, file, offset)?;
        project.location(span)
    }
    fn hover(&mut self, uri: &str, offset: u32) -> Option<Hover<'_>> {
        let (project, file) = self.open_project(uri)?;
        let resolved = project.db.resolve(&project.modules);
        hover::describe(
            &project.db,
            &resolved,
            project.binding_types.as_ref(),
            file,
            offset,
        )
    }
    fn references(
        &mut self,
        uri: &str,
        offset: u32,
        include_declaration: bool,
    ) -> Vec<Location<'_>> {
        let Some((project, file)) = self.open_project(uri) else {
            return Vec::new();
        };
        let resolved = project.db.resolve(&project.modules);
        navigation::references(&project.db, &resolved, file, offset, include_declaration)
            .into_iter()
            .filter_map(|span| project.location(span))
            .collect()
    }
    fn complete(&mut self, uri: &str, offset: u32) -> Vec<Completion> {
        let Some((project, file)) = self.open_project(uri) else {
            return Vec::new();
        };
        completion::complete(project, file, offset)
    }

    fn quick_fixes(
        &mut self,
        uri: &str,
        start: u32,
        end: u32,
        buffers: &[Buffer<'_>],
    ) -> Vec<QuickFix> {
        let Some((project, file)) = self.open_project(uri) else {
            return Vec::new();
        };
        quick_fix::actions(project, Span { file, start, end }, uri, buffers)
    }

    fn prepare_rename(&mut self, uri: &str, offset: u32) -> Option<Span> {
        let context = Context::classify(uri, local_path(uri).as_deref());
        let (project, file) = self.open_project(uri)?;
        let resolved = project.db.resolve(&project.modules);
        let selection = rename::select(&project.db, &resolved, file, offset)?;
        let location = project.location(selection.declaration)?;
        rename::editable(&context, &location.uri).then_some(selection.cursor)
    }

    fn rename(
        &mut self,
        uri: &str,
        offset: u32,
        name: &str,
        buffers: &[Buffer<'_>],
    ) -> Result<Vec<RenameFile>, String> {
        let context = Context::classify(uri, local_path(uri).as_deref());
        let files = open_files(buffers);
        rename::edits(&context, &files, uri, offset, name)
    }
}

fn open_files<'a>(buffers: &[Buffer<'a>]) -> Vec<OpenFile<'a>> {
    buffers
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
        .collect()
}

struct LoadedProject<'a> {
    modules: Vec<Module>,
    open: Vec<(FileId, &'a str)>,
    incomplete: Option<io::Error>,
}

fn load_project<'a>(
    db: &mut Database,
    root: &Path,
    target: Target,
    files: &'a [OpenFile<'_>],
    sources: &mut SourceMap,
) -> LoadedProject<'a> {
    let (paths, mut incomplete) = match source_files(root, target.mode()) {
        Ok(paths) => (paths, None),
        Err(error) => (Vec::new(), Some(error)),
    };
    let mut inputs: BTreeMap<_, _> = paths.into_iter().map(|path| (path, None)).collect();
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
        let module = match module_path(root, &path) {
            Ok(module) => module,
            Err(error) => {
                incomplete.get_or_insert(error);
                continue;
            }
        };
        let id = if let Some(overlay) = overlay {
            let id = add_source(db, sources, overlay.uri, overlay.text);
            if overlay.targets(target) {
                open.push((id, overlay.uri));
            }
            id
        } else {
            match read_source(&path) {
                Ok(text) => add_source(db, sources, &path.to_string_lossy(), &text),
                Err(error) => {
                    incomplete.get_or_insert(error);
                    continue;
                }
            }
        };
        modules.push(Module::new(id, module));
    }
    LoadedProject {
        modules,
        open,
        incomplete,
    }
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

fn diagnose(db: &mut Database, modules: &[Module]) -> (Vec<Lesion>, Option<BindingTypes>) {
    let mut stale = u32::try_from(modules.len()).expect("source count fits in FileId");
    while db.remove_source(FileId(stale)) {
        stale += 1;
    }
    match necrosis_check::analyze(db, modules) {
        Ok(analysis) => {
            let mut lesions = analysis.report.lesions;
            lesions.extend(necrosis_lint::inspect(&analysis.resolved, false));
            (lesions, Some(analysis.inferred.into_binding_types()))
        }
        Err(report) => (report.lesions, None),
    }
}

fn file_uri(path: &str) -> String {
    const ESCAPE: &AsciiSet = &NON_ALPHANUMERIC
        .remove(b'/')
        .remove(b'-')
        .remove(b'_')
        .remove(b'.')
        .remove(b'~');
    format!("file://{}", utf8_percent_encode(path, ESCAPE))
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
