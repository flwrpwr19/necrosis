//! File inputs and memoized queries used by the resolver.

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::{Module, Resolved};
use necrosis_diags::{FileId, Span};

use necrosis_syntax::{parse_tome, ParseResult, TomeItem};

/// A top-level declaration, before name resolution.
#[derive(Debug, PartialEq, Eq)]
pub struct Symbol {
    pub name: String,
    pub kind: SymbolKind,
    pub span: Span,
    pub exported: bool,
}

/// The syntax that introduced a declaration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SymbolKind {
    Rite,
    Culture,
    Tissue,
    Enum,
    TypeAlias,
    Graft,
    Fossil,
    Vessel,
    Token,
    Surface,
}

/// An import edge whose target has yet to be resolved.
#[derive(Debug, PartialEq, Eq)]
pub struct Import {
    pub path: Vec<String>,
    pub alias: Option<String>,
    pub span: Span,
    pub reexported: bool,
}

/// Project files and their outgoing import edges.
#[derive(Debug, Default)]
pub struct TomeGraph {
    imports: BTreeMap<u32, Arc<[Import]>>,
}

impl TomeGraph {
    /// Files in ascending ID order, including files with no imports.
    pub fn files(&self) -> impl Iterator<Item = FileId> + '_ {
        self.imports.keys().copied().map(FileId)
    }

    /// The imports in source order. An unknown file has no edges.
    #[must_use]
    pub fn imports(&self, file: FileId) -> &[Import] {
        self.imports.get(&file.0).map_or(&[], AsRef::as_ref)
    }
}

/// The number of query executions, excluding cache hits.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ExecutionCounts {
    pub parses: usize,
    pub symbol_tables: usize,
    pub import_lists: usize,
    pub graphs: usize,
}

#[derive(Clone)]
struct FileQueries {
    source: Arc<str>,
    parse: Option<Arc<ParseResult>>,
    symbols: Option<Arc<[Symbol]>>,
    imports: Option<Arc<[Import]>>,
}

/// Stores source inputs and reuses results until one of their inputs changes.
#[derive(Default)]
pub struct Database {
    files: BTreeMap<u32, FileQueries>,
    graph: Option<Arc<TomeGraph>>,
    resolved: Option<(Vec<Module>, Arc<Resolved>)>,
    stats: ExecutionCounts,
}

impl Database {
    /// Add or replace a source. Writing identical text keeps its caches intact.
    pub fn set_source(&mut self, file: FileId, source: &str) {
        if self
            .files
            .get(&file.0)
            .is_some_and(|entry| entry.source.as_ref() == source)
        {
            return;
        }
        self.files.insert(
            file.0,
            FileQueries {
                source: Arc::from(source),
                parse: None,
                symbols: None,
                imports: None,
            },
        );
        self.graph = None;
        self.resolved = None;
    }

    /// Create a temporary snapshot sharing unchanged source and syntax data.
    #[must_use]
    pub fn with_source(&self, file: FileId, source: &str) -> Self {
        let mut snapshot = Self {
            files: self.files.clone(),
            ..Self::default()
        };
        snapshot.set_source(file, source);
        snapshot
    }

    /// Remove a source and invalidate the project graph if the file existed.
    pub fn remove_source(&mut self, file: FileId) -> bool {
        let removed = self.files.remove(&file.0).is_some();
        if removed {
            self.graph = None;
            self.resolved = None;
        }
        removed
    }

    /// The current source text, if the file is loaded.
    #[must_use]
    pub fn source(&self, file: FileId) -> Option<&str> {
        self.files.get(&file.0).map(|entry| entry.source.as_ref())
    }

    /// Parse a known file, retaining both the partial AST and its diagnostics.
    pub fn parse(&mut self, file: FileId) -> Option<Arc<ParseResult>> {
        let entry = self.files.get_mut(&file.0)?;
        let parsed = entry.parse.get_or_insert_with(|| {
            self.stats.parses += 1;
            Arc::new(parse_tome(file, &entry.source))
        });
        Some(Arc::clone(parsed))
    }

    /// Collect local declarations in source order, including duplicates.
    pub fn symbols(&mut self, file: FileId) -> Option<Arc<[Symbol]>> {
        let entry = self.files.get(&file.0)?;
        if let Some(symbols) = &entry.symbols {
            return Some(Arc::clone(symbols));
        }
        let parse = self.parse(file)?;
        let symbols: Arc<[Symbol]> = parse
            .tome
            .items
            .iter()
            .filter_map(|item| {
                let (node, exported) = unwrap_export(&item.node);
                let (name, kind) = match node {
                    TomeItem::Rite(decl) | TomeItem::ExternC(decl) => {
                        (decl.name.clone(), SymbolKind::Rite)
                    }
                    TomeItem::Culture(decl) => (decl.name.clone(), SymbolKind::Culture),
                    TomeItem::Tissue(decl) => (decl.name.clone(), SymbolKind::Tissue),
                    TomeItem::Enum(decl) => (decl.name.clone(), SymbolKind::Enum),
                    TomeItem::TypeAlias(decl) => (decl.name.clone(), SymbolKind::TypeAlias),
                    TomeItem::Graft(decl) => (decl.name.clone(), SymbolKind::Graft),
                    TomeItem::Fossil(decl) => (decl.name.clone(), SymbolKind::Fossil),
                    TomeItem::Vessel(decl) => (decl.name.clone(), SymbolKind::Vessel),
                    TomeItem::Token(decl) => {
                        (format!("token.{}", decl.path.join(".")), SymbolKind::Token)
                    }
                    TomeItem::Surface(decl) => (decl.name.clone(), SymbolKind::Surface),
                    _ => return None,
                };
                Some(Symbol {
                    name,
                    kind,
                    span: item.span,
                    exported,
                })
            })
            .collect();
        self.files.get_mut(&file.0)?.symbols = Some(Arc::clone(&symbols));
        self.stats.symbol_tables += 1;
        Some(symbols)
    }

    fn imports(&mut self, file: FileId) -> Option<Arc<[Import]>> {
        let entry = self.files.get(&file.0)?;
        if let Some(imports) = &entry.imports {
            return Some(Arc::clone(imports));
        }
        let parse = self.parse(file)?;
        let imports: Arc<[Import]> = parse
            .tome
            .items
            .iter()
            .filter_map(|item| {
                let (node, reexported) = unwrap_export(&item.node);
                let TomeItem::GraftStmt(graft) = node else {
                    return None;
                };
                Some(Import {
                    path: graft.path.clone(),
                    alias: graft.alias.clone(),
                    span: item.span,
                    reexported,
                })
            })
            .collect();
        self.files.get_mut(&file.0)?.imports = Some(Arc::clone(&imports));
        self.stats.import_lists += 1;
        Some(imports)
    }

    /// Collect unresolved import edges, reusing cached lists of unchanged files.
    pub fn tome_graph(&mut self) -> Arc<TomeGraph> {
        if let Some(graph) = &self.graph {
            return Arc::clone(graph);
        }
        let files: Vec<_> = self.files.keys().copied().collect();
        let imports = files
            .into_iter()
            .filter_map(|id| self.imports(FileId(id)).map(|imports| (id, imports)))
            .collect();
        let graph = Arc::new(TomeGraph { imports });
        self.graph = Some(Arc::clone(&graph));
        self.stats.graphs += 1;
        graph
    }

    /// Resolve a project with the supplied tome paths and their file IDs.
    pub fn resolve(&mut self, modules: &[Module]) -> Arc<Resolved> {
        if let Some((previous, result)) = &self.resolved {
            if previous == modules {
                return Arc::clone(result);
            }
        }
        let result = Arc::new(crate::resolve::resolve(self, modules));
        self.resolved = Some((modules.to_vec(), Arc::clone(&result)));
        result
    }

    /// Query execution counts for this database's lifetime.
    #[must_use]
    pub fn stats(&self) -> ExecutionCounts {
        self.stats
    }
}

pub(crate) fn unwrap_export(mut node: &TomeItem) -> (&TomeItem, bool) {
    let mut exported = false;
    while let TomeItem::Expose(inner) = node {
        exported = true;
        node = &inner.node;
    }
    (node, exported)
}
