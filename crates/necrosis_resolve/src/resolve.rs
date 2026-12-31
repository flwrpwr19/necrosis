//! Project-level declaration and import resolution.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use necrosis_diags::{FileId, Lesion, Severity, Span};
use necrosis_syntax::{ParseResult, TomeItem};

use crate::query::{Database, Import, SymbolKind};
use crate::scope::Scope;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Module {
    pub file: FileId,
    pub path: Vec<String>,
    bundled: bool,
    packaged: bool,
}

impl Module {
    pub fn new(file: FileId, path: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self {
            file,
            path: path.into_iter().map(Into::into).collect(),
            bundled: false,
            packaged: false,
        }
    }

    /// Mark this module as part of a dependency whose name is the first path component.
    #[must_use]
    pub fn in_package(mut self) -> Self {
        self.packaged = true;
        self
    }

    /// A compiler-supplied tome under `std` with private intrinsic access.
    #[must_use]
    pub fn bundled_std(file: FileId, name: &str) -> Self {
        Self {
            bundled: true,
            ..Self::new(file, ["std", name])
        }
    }
}

/// An index into the definitions of one resolution result.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SymbolId(pub usize);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Symbol(SymbolId),
    Variant { tissue: SymbolId, ordinal: usize },
    Module(FileId),
    Builtin(&'static str),
}

#[derive(Debug)]
pub struct Definition {
    pub name: String,
    pub span: Span,
    pub kind: Option<SymbolKind>,
}

/// A resolved name occurrence. The span is the nearest enclosing AST node
/// when the syntax tree has no separate span for the expression.
#[derive(Debug)]
pub struct Reference {
    pub path: Vec<String>,
    pub span: Span,
    pub target: Target,
}

/// Semantic inputs for the type checker. References follow AST traversal order.
#[derive(Debug, Default)]
pub struct Resolved {
    pub tomes: Vec<(FileId, Arc<ParseResult>)>,
    pub definitions: Vec<Definition>,
    pub references: Vec<Reference>,
    /// Import edges with a resolved target, kept separate from expression references.
    pub import_references: Vec<Reference>,
    pub lesions: Vec<Lesion>,
    pub(crate) enum_members: BTreeMap<usize, BTreeMap<String, usize>>,
    pub(crate) bundled_std: BTreeMap<String, FileId>,
    pub visibility: BTreeMap<u32, BTreeMap<String, Target>>,
    pub(crate) imports: BTreeMap<u32, Vec<(String, Target)>>,
}

impl Resolved {
    #[must_use]
    pub fn is_bundled_std(&self, file: FileId) -> bool {
        self.bundled_std.values().any(|&bundled| bundled == file)
    }

    #[must_use]
    pub fn exports(&self, file: FileId) -> &BTreeMap<String, Target> {
        static EMPTY: BTreeMap<String, Target> = BTreeMap::new();
        self.visibility.get(&file.0).unwrap_or(&EMPTY)
    }

    /// The names a tome imports, in alphabetical order.
    #[must_use]
    pub fn imported(&self, file: FileId) -> &[(String, Target)] {
        self.imports.get(&file.0).map_or(&[], Vec::as_slice)
    }

    /// The variants of an enum and their ordinals. Other symbols have none.
    pub fn variants(&self, symbol: SymbolId) -> impl Iterator<Item = (&str, usize)> {
        self.enum_members
            .get(&symbol.0)
            .into_iter()
            .flatten()
            .map(|(name, &ordinal)| (name.as_str(), ordinal))
    }

    /// Resolve a widget name in the editor, using its reference when the
    /// surface parsed successfully and the tome bindings during recovery.
    #[must_use]
    pub fn widget_name(&self, file: FileId, start: u32, name: &str) -> Option<&'static str> {
        let reference = self.references.iter().find(|reference| {
            reference.span.file == file && reference.span.start == start && reference.path == [name]
        });
        let target = if let Some(reference) = reference {
            reference.target
        } else {
            if self.definitions.iter().any(|definition| {
                definition.kind.is_some() && definition.span.file == file && definition.name == name
            }) {
                return None;
            }
            self.imports
                .get(&file.0)
                .into_iter()
                .flatten()
                .find_map(|(alias, target)| (alias == name).then_some(*target))
                .or_else(|| builtin_member("ui", name))?
        };
        match target {
            Target::Builtin(name) if builtin_member("ui", name).is_some() => Some(name),
            _ => None,
        }
    }

    pub(crate) fn define(&mut self, name: &str, span: Span, kind: Option<SymbolKind>) -> Target {
        let id = SymbolId(self.definitions.len());
        self.definitions.push(Definition {
            name: name.into(),
            span,
            kind,
        });
        Target::Symbol(id)
    }

    pub(crate) fn lesion(&mut self, code: &str, span: Span, message: String, reckoning: Vec<Span>) {
        self.lesions.push(Lesion {
            severity: Severity::Error,
            code: code.into(),
            span,
            message,
            cause: None,
            reckoning,
            prognosis: None,
        });
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Binding {
    pub(crate) target: Target,
    pub(crate) span: Span,
    pub(crate) exported: bool,
}

pub(crate) type Tables = BTreeMap<u32, BTreeMap<String, Binding>>;

pub(crate) fn member(
    tables: &Tables,
    resolved: &Resolved,
    target: Target,
    name: &str,
) -> Result<Target, Option<Span>> {
    match target {
        Target::Module(file) => match tables.get(&file.0).and_then(|table| table.get(name)) {
            Some(binding) if binding.exported => Ok(binding.target),
            Some(binding) => Err(Some(binding.span)),
            None => Err(None),
        },
        Target::Builtin("std") if resolved.bundled_std.contains_key(name) => {
            Ok(Target::Module(resolved.bundled_std[name]))
        }
        Target::Builtin("intrinsic") => builtin_member("std", name).ok_or(None),
        Target::Builtin(parent) => builtin_member(parent, name).ok_or(None),
        Target::Symbol(tissue) => resolved
            .enum_members
            .get(&tissue.0)
            .and_then(|members| members.get(name))
            .map(|&ordinal| Target::Variant { tissue, ordinal })
            .ok_or(None),
        Target::Variant { .. } => Err(None),
    }
}

pub(crate) fn builtin_member(parent: &str, name: &str) -> Option<Target> {
    let names: &[&str] = match parent {
        "std" => &[
            "io",
            "env",
            "fmt",
            "collections",
            "ui",
            "math",
            "mem",
            "ops",
            "cmp",
            "text",
            "str",
            "option",
            "result",
            "iter",
        ],
        "io" => &[
            "println",
            "eprintln",
            "print",
            "read_line",
            "read_all",
            "read_to_string",
            "write",
            "write_bytes",
            "read_bytes",
        ],
        "env" => &["args"],
        // Programs see the tome `std::fmt` in place of this one, so `from_bytes` is only for
        // our own `std::str`. As a member of `str`, it would need no graft.
        "fmt" => &["format", "display", "from_bytes"],
        "option" => &["Option"],
        "result" => &["Result"],
        "Option" => &["Some", "None"],
        "Result" => &["Ok", "Err"],
        "collections" => &["Vec", "Map", "Set", "Queue"],
        "Vec" if name == "new" => return Some(Target::Builtin("Vec::new")),
        "Map" if name == "new" => return Some(Target::Builtin("Map::new")),
        "Set" if name == "new" => return Some(Target::Builtin("Set::new")),
        "Queue" if name == "new" => return Some(Target::Builtin("Queue::new")),
        "ui" if name == "spawn" => return Some(Target::Builtin("ui::spawn")),
        "ui" if name == "show" => return Some(Target::Builtin("ui::show")),
        "ui" => &[
            "Text",
            "Button",
            "Row",
            "Column",
            "Grid",
            "Scroll",
            "Overlay",
            "Spacer",
            "Input",
            "List",
            "Dialog",
            "Heading",
            "Paragraph",
            "Link",
        ],
        _ => &[],
    };
    names
        .iter()
        .copied()
        .find(|item| *item == name)
        .map(Target::Builtin)
}

pub(crate) fn missing(result: &mut Resolved, path: &[String], span: Span, private: Option<Span>) {
    let name = path.join("::");
    if let Some(declaration) = private {
        result.lesion(
            "E104",
            span,
            format!("name `{name}` is private"),
            vec![declaration],
        );
    } else {
        result.lesion(
            "E101",
            span,
            format!("unresolved name `{name}`"),
            Vec::new(),
        );
    }
}

struct Edge<'a> {
    import: &'a Import,
    base: Option<Target>,
    suffix: &'a [String],
}

type ModulePaths = BTreeMap<Vec<String>, FileId>;

fn import_base(path: &[String], paths: &ModulePaths) -> Option<(Target, usize)> {
    (1..=path.len()).rev().find_map(|count| {
        paths
            .get(&path[..count])
            .map(|&file| (Target::Module(file), count))
    })
}

fn edges<'a>(
    imports: &'a [Import],
    paths: &ModulePaths,
    local_paths: Option<&ModulePaths>,
    bundled: bool,
) -> Vec<Edge<'a>> {
    imports
        .iter()
        .map(|import| {
            if bundled && import.path.first().is_some_and(|name| name == "intrinsic") {
                return Edge {
                    import,
                    base: Some(Target::Builtin("intrinsic")),
                    suffix: &import.path[1..],
                };
            }
            let local = local_paths
                .and_then(|paths| import_base(&import.path, paths))
                .or_else(|| import_base(&import.path, paths));
            let base = local.or_else(|| match import.path.first().map(String::as_str) {
                Some("std") => Some((Target::Builtin("std"), 1)),
                _ => None,
            });
            Edge {
                import,
                base: base.map(|(target, _)| target),
                suffix: &import.path[base.map_or(0, |(_, count)| count)..],
            }
        })
        .collect()
}

fn insert(
    table: &mut BTreeMap<String, Binding>,
    name: &str,
    binding: Binding,
    result: &mut Resolved,
) -> bool {
    match table.entry(name.into()) {
        std::collections::btree_map::Entry::Occupied(previous) => {
            result.lesion(
                "E105",
                binding.span,
                format!("duplicate declaration of `{name}`"),
                vec![previous.get().span],
            );
            false
        }
        std::collections::btree_map::Entry::Vacant(slot) => {
            slot.insert(binding);
            true
        }
    }
}

/// Visit dependencies before their importers. A stack entry records the edge
/// used to reach the file so cycles retain the original import spans.
fn bind_imports(edges: &BTreeMap<u32, Vec<Edge<'_>>>, tables: &mut Tables, result: &mut Resolved) {
    let mut done = BTreeSet::new();
    let mut active = BTreeSet::new();

    for &root in edges.keys() {
        if done.contains(&root) {
            continue;
        }
        let mut stack = vec![(root, 0, None)];
        active.insert(root);
        while let Some((file, next, _)) = stack.last_mut() {
            let current = *file;
            let Some(edge) = edges[&current].get(*next) else {
                active.remove(&current);
                done.insert(current);
                stack.pop();
                continue;
            };
            let dependency = match edge.base {
                Some(Target::Module(file)) => Some(file.0),
                _ => None,
            };
            if let Some(dep) = dependency {
                if active.contains(&dep) {
                    *next += 1;
                    let reckoning = stack
                        .iter()
                        .skip_while(|(file, _, _)| *file != dep)
                        .skip(1)
                        .filter_map(|(_, _, via)| *via)
                        .collect();
                    result.lesion(
                        "E102",
                        edge.import.span,
                        "circular tome import".into(),
                        reckoning,
                    );
                    continue;
                }
                if !done.contains(&dep) {
                    active.insert(dep);
                    stack.push((dep, 0, Some(edge.import.span)));
                    continue;
                }
            }
            *next += 1;
            let target = edge.base.ok_or(None).and_then(|base| {
                edge.suffix
                    .iter()
                    .try_fold(base, |target, part| member(tables, result, target, part))
            });
            let import = edge.import;
            match target {
                Ok(target) => {
                    result.import_references.push(Reference {
                        path: import.path.clone(),
                        span: import.span,
                        target,
                    });
                    let name = import.alias.as_ref().or_else(|| import.path.last());
                    if let Some(name) = name {
                        if insert(
                            tables.entry(current).or_default(),
                            name,
                            Binding {
                                target,
                                span: import.span,
                                exported: import.reexported,
                            },
                            result,
                        ) {
                            result
                                .imports
                                .entry(current)
                                .or_default()
                                .push((name.clone(), target));
                        }
                    }
                }
                Err(private) => {
                    missing(result, &import.path, import.span, private);
                }
            }
        }
    }
}

fn register_enums(tables: &Tables, result: &mut Resolved) {
    let mut duplicates = Vec::new();
    for (file, parsed) in &result.tomes {
        for item in &parsed.tome.items {
            let (node, _) = crate::query::unwrap_export(&item.node);
            let TomeItem::Enum(decl) = node else {
                continue;
            };
            let Some(binding) = tables[&file.0].get(&decl.name) else {
                continue;
            };
            let Target::Symbol(id) = binding.target else {
                continue;
            };
            if binding.span != item.span {
                continue;
            }
            let members = result.enum_members.entry(id.0).or_default();
            for (ordinal, variant) in decl.variants.iter().enumerate() {
                match members.entry(variant.name.clone()) {
                    std::collections::btree_map::Entry::Occupied(previous) => {
                        duplicates.push((
                            variant.name.clone(),
                            variant.span,
                            decl.variants[*previous.get()].span,
                        ));
                    }
                    std::collections::btree_map::Entry::Vacant(slot) => {
                        slot.insert(ordinal);
                    }
                }
            }
        }
    }
    for (name, span, previous) in duplicates {
        result.lesion(
            "E105",
            span,
            format!("duplicate variant `{name}`"),
            vec![previous],
        );
    }
}

fn module_edges<'a>(
    modules: &[&Module],
    paths: &ModulePaths,
    graph: &'a crate::query::TomeGraph,
) -> BTreeMap<u32, Vec<Edge<'a>>> {
    // Within a library, imports use the same src-relative names as when
    // checking that library on its own. The consuming application cannot
    // supply a missing sibling tome.
    let mut dependencies = ModulePaths::new();
    let mut package_tomes = BTreeMap::<&str, ModulePaths>::new();
    for module in modules {
        if module.packaged
            || module.bundled
            || module.path.first().is_some_and(|name| name == "std")
        {
            dependencies.insert(module.path.clone(), module.file);
        }
        if module.packaged {
            if let Some((name, relative)) = module.path.split_first() {
                let local = if relative.is_empty() {
                    vec!["lib".to_owned()]
                } else {
                    relative.to_vec()
                };
                package_tomes
                    .entry(name)
                    .or_default()
                    .insert(local, module.file);
            }
        }
    }
    modules
        .iter()
        .map(|module| {
            let local = module
                .packaged
                .then(|| module.path.first())
                .flatten()
                .and_then(|name| package_tomes.get(name.as_str()));
            let visible = if module.packaged {
                &dependencies
            } else {
                paths
            };
            (
                module.file.0,
                edges(graph.imports(module.file), visible, local, module.bundled),
            )
        })
        .collect()
}

pub(crate) fn resolve(db: &mut Database, modules: &[Module]) -> Resolved {
    let mut result = Resolved::default();
    let graph = db.tome_graph();
    let mut tables = Tables::new();
    let mut accepted = Vec::with_capacity(modules.len());
    let mut paths = BTreeMap::new();

    for module in modules {
        let Some(parse) = db.parse(module.file) else {
            continue;
        };
        if tables.contains_key(&module.file.0) {
            continue;
        }
        accepted.push(module);
        let file = module.file;
        if module.bundled {
            if let [_, name] = module.path.as_slice() {
                result.bundled_std.insert(name.clone(), file);
            }
        }
        let span = Span {
            file,
            start: 0,
            end: 0,
        };
        match paths.entry(module.path.clone()) {
            std::collections::btree_map::Entry::Occupied(entry) => result.lesion(
                "E105",
                span,
                format!("duplicate tome path `{}`", module.path.join("::")),
                vec![Span {
                    file: *entry.get(),
                    ..span
                }],
            ),
            std::collections::btree_map::Entry::Vacant(entry) => {
                entry.insert(file);
            }
        }
        result.lesions.extend(parse.lesions.iter().cloned());
        result.tomes.push((file, parse));
        let table = tables.entry(file.0).or_default();
        if let Some(symbols) = db.symbols(file) {
            for symbol in symbols.iter() {
                let target = result.define(&symbol.name, symbol.span, Some(symbol.kind));
                insert(
                    table,
                    &symbol.name,
                    Binding {
                        target,
                        span: symbol.span,
                        exported: symbol.exported,
                    },
                    &mut result,
                );
            }
        }
    }

    register_enums(&tables, &mut result);
    let edges = module_edges(&accepted, &paths, &graph);
    bind_imports(&edges, &mut tables, &mut result);
    for imports in result.imports.values_mut() {
        imports.sort_unstable_by(|(left, _), (right, _)| left.cmp(right));
    }
    result.visibility = tables
        .iter()
        .map(|(&file, table)| {
            (
                file,
                table
                    .iter()
                    .filter(|(_, binding)| binding.exported)
                    .map(|(name, binding)| (name.clone(), binding.target))
                    .collect(),
            )
        })
        .collect();

    let tomes = std::mem::take(&mut result.tomes);
    for (file, parsed) in &tomes {
        if parsed
            .lesions
            .iter()
            .any(|lesion| lesion.severity == Severity::Error)
        {
            continue;
        }
        Scope::new(*file, &tables, &mut result).walk(&parsed.tome);
    }
    result.tomes = tomes;
    result
        .lesions
        .sort_by_key(|lesion| (lesion.span.file.0, lesion.span.start));
    result
}
