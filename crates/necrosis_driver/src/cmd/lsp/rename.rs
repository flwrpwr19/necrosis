use std::collections::BTreeMap;

use necrosis_diags::{FileId, Severity, Span};
use necrosis_lsp::RenameFile;
use necrosis_resolve::query::{Database, SymbolKind};
use necrosis_resolve::{Resolved, SymbolId, Target as Binding};
use necrosis_syntax::{lex, TokenKind};

use super::{
    add_source, load_packages, load_project, local_path, navigation, source_files, Context, Mode,
    OpenFile, Project, Target,
};

pub(super) struct Selection {
    symbol: SymbolId,
    pub(super) declaration: Span,
    pub(super) cursor: Span,
}

pub(super) fn select(
    db: &Database,
    resolved: &Resolved,
    file: FileId,
    offset: u32,
) -> Option<Selection> {
    let tokens = lex(file, db.source(file)?).tokens;
    let index = navigation::cursor_index(&tokens, offset)?;
    let cursor = &tokens[index];
    let Binding::Symbol(symbol) = navigation::target_at(db, resolved, &tokens, index)? else {
        return None;
    };
    let definition = resolved.definitions.get(symbol.0)?;
    let declaration = name_span(db, resolved, symbol)?;
    let old = leaf(&definition.name);
    if cursor.text != old {
        // An explicit alias is a separate spelling.
        return None;
    }
    Some(Selection {
        symbol,
        declaration,
        cursor: cursor.span,
    })
}

fn leaf(name: &str) -> &str {
    name.rsplit('.').next().unwrap_or(name)
}

fn name_span(db: &Database, resolved: &Resolved, symbol: SymbolId) -> Option<Span> {
    let definition = resolved.definitions.get(symbol.0)?;
    let span = definition.span;
    let source = db
        .source(span.file)?
        .get(span.start as usize..span.end as usize)?;
    match definition.kind {
        Some(SymbolKind::Surface | SymbolKind::Token | SymbolKind::Vessel) => {}
        None if lex(span.file, source).tokens.first()?.kind == TokenKind::Vessel => {}
        _ => return None,
    }
    let name = navigation::name_span(db, span, &definition.name)?;
    let spelling = db
        .source(name.file)?
        .get(name.start as usize..name.end as usize)?;
    let leaf = leaf(&definition.name);
    if !spelling.ends_with(leaf) {
        return None;
    }
    Some(Span {
        start: name.end - u32::try_from(leaf.len()).ok()?,
        ..name
    })
}

pub(super) fn editable(context: &Context, uri: &str) -> bool {
    match context {
        Context::Standalone(active) => uri == active,
        Context::Project(root, _) => local_path(uri)
            .is_some_and(|path| path.starts_with(root) && !path.starts_with(root.join("target"))),
    }
}

pub(super) fn edits(
    context: &Context,
    files: &[OpenFile<'_>],
    uri: &str,
    offset: u32,
    name: &str,
) -> Result<Vec<RenameFile>, String> {
    let tokens = lex(FileId(0), name).tokens;
    if tokens.len() != 2
        || tokens[0].kind != TokenKind::Ident
        || tokens[0].text != name
        || name == "_"
    {
        return Err("Enter a valid Necrosis identifier.".into());
    }
    let mut projects = snapshots(context, files)?;
    let origin = projects
        .first_mut()
        .ok_or("No project snapshot is available.")?;
    let file = *origin
        .open
        .get(uri)
        .ok_or("Open the source file before renaming.")?;
    let resolved = origin.db.resolve(&origin.modules);
    let selection = select(&origin.db, &resolved, file, offset)
        .ok_or("Place the cursor on a surface, token, or vessel name.")?;
    let declaration = origin
        .location(selection.declaration)
        .ok_or("The declaration is read-only.")?;
    if !editable(context, &declaration.uri) {
        return Err("The declaration is outside the editable project sources.".into());
    }
    let target_uri = declaration.uri;
    let old = resolved.definitions[selection.symbol.0].name.clone();
    if leaf(&old) == name {
        return Ok(Vec::new());
    }
    let mut edits = BTreeMap::<String, RenameFile>::new();
    let mut targets = Vec::new();
    for project in &mut projects {
        let resolved = project.db.resolve(&project.modules);
        if has_errors(&resolved) {
            return Err("Resolve the project's syntax and name errors before renaming.".into());
        }
        let target = resolved
            .definitions
            .iter()
            .enumerate()
            .find_map(|(index, definition)| {
                if definition.name != old {
                    return None;
                }
                let span = name_span(&project.db, &resolved, SymbolId(index))?;
                if span.start != selection.declaration.start
                    || span.end != selection.declaration.end
                {
                    return None;
                }
                (project.location(span)?.uri == target_uri).then_some((SymbolId(index), span))
            });
        if let Some((symbol, span)) = target {
            collect(
                project,
                &resolved,
                context,
                symbol,
                span,
                leaf(&old),
                &mut edits,
            )?;
        }
        targets.push((resolved, target.map(|(symbol, _)| symbol)));
    }
    for (project, (before, target)) in projects.iter().zip(targets) {
        validate(project, &before, target, &old, name, &edits)?;
    }
    Ok(edits.into_values().collect())
}

fn snapshots(context: &Context, files: &[OpenFile<'_>]) -> Result<Vec<Project>, String> {
    let Context::Project(root, active) = context else {
        let file = files
            .iter()
            .find(|file| &file.context == context)
            .ok_or("Open the source file before renaming.")?;
        let mut project = Project::default();
        let id = add_source(&mut project.db, &mut project.sources, file.uri, file.text);
        project.open.insert(file.uri.to_owned(), id);
        project
            .modules
            .push(necrosis_resolve::Module::new(id, ["editor"]));
        super::super::stdlib::add(&mut project.sources, &mut project.db, &mut project.modules);
        return Ok(vec![project]);
    };
    let all = [Target::Native, Target::Web, Target::Test];
    let targets = std::iter::once(*active).chain(all.into_iter().filter(|target| target != active));
    let mut projects = Vec::new();
    for target in targets {
        let extra = match target {
            Target::Native => None,
            Target::Web => Some("web"),
            Target::Test => Some("tests"),
        };
        if target != *active {
            if let Some(dir) = extra {
                let folder = root.join(dir);
                let has_open = files
                    .iter()
                    .any(|file| file.context.scope() == context.scope() && file.targets(target));
                let has_sources = folder.try_exists().map_err(|error| error.to_string())?
                    && !source_files(&folder, Mode::Syntax)
                        .map_err(|error| error.to_string())?
                        .is_empty();
                if !has_open && !has_sources {
                    continue;
                }
            }
        }
        let mut project = Project::default();
        let loaded = load_project(&mut project.db, root, target, files, &mut project.sources);
        if let Some(error) = loaded.incomplete {
            return Err(format!("Could not read the complete project: {error}"));
        }
        project.modules = loaded.modules;
        project.open.extend(
            loaded
                .open
                .into_iter()
                .map(|(file, uri)| (uri.to_owned(), file)),
        );
        load_packages(
            &mut project.db,
            &mut project.sources,
            &mut project.modules,
            root,
            target,
        )
        .map_err(|error| format!("Could not load the project dependencies: {error}"))?;
        super::super::stdlib::add(&mut project.sources, &mut project.db, &mut project.modules);
        projects.push(project);
    }
    Ok(projects)
}

fn collect(
    project: &Project,
    resolved: &Resolved,
    context: &Context,
    symbol: SymbolId,
    declaration: Span,
    old: &str,
    edits: &mut BTreeMap<String, RenameFile>,
) -> Result<(), String> {
    let uses = navigation::reference_spans(&project.db, resolved, Binding::Symbol(symbol), true)
        .ok_or("Some references cannot be located precisely. Rename would leave them behind.")?;
    for span in std::iter::once(declaration).chain(uses) {
        let location = project
            .location(span)
            .ok_or("A reference is in a read-only source.")?;
        if location.text.get(span.start as usize..span.end as usize) != Some(old) {
            // References spelled with an explicit alias keep their spelling.
            continue;
        }
        if !editable(context, &location.uri) {
            return Err("A reference is outside the editable project sources.".into());
        }
        let file = edits
            .entry(location.uri.clone())
            .or_insert_with(|| RenameFile {
                uri: location.uri,
                text: location.text.to_owned(),
                spans: Vec::new(),
            });
        if file.text != location.text {
            return Err("Project sources changed during rename. Try again.".into());
        }
        let span = Span {
            file: FileId(0),
            ..span
        };
        match file
            .spans
            .binary_search_by_key(&span.start, |existing| existing.start)
        {
            Ok(index) if file.spans[index].end != span.end => {
                return Err("Project targets disagree on a rename range.".into());
            }
            Ok(_) => {}
            Err(index) => file.spans.insert(index, span),
        }
    }
    Ok(())
}

fn validate(
    project: &Project,
    before: &Resolved,
    target: Option<SymbolId>,
    old: &str,
    name: &str,
    edits: &BTreeMap<String, RenameFile>,
) -> Result<(), String> {
    let mut db = Database::default();
    for module in &project.modules {
        let file = module.file;
        let text = project
            .db
            .source(file)
            .ok_or("Missing project source during rename.")?;
        let span = Span {
            file,
            start: 0,
            end: 0,
        };
        if let Some(edit) = project
            .location(span)
            .and_then(|location| edits.get(&location.uri))
        {
            let mut source = text.to_owned();
            for span in edit.spans.iter().rev() {
                let range = span.start as usize..span.end as usize;
                if source.get(range.clone()) != Some(leaf(old)) {
                    return Err("A rename range changed or overlaps another edit.".into());
                }
                source.replace_range(range, name);
            }
            db.set_source(file, &source);
        } else {
            db.set_source(file, text);
        }
    }
    let after = db.resolve(&project.modules);
    let expected = old.strip_suffix(leaf(old)).unwrap_or_default().to_owned() + name;
    if has_errors(&after)
        || before.definitions.len() != after.definitions.len()
        || before
            .definitions
            .iter()
            .zip(&after.definitions)
            .enumerate()
            .any(|(i, (old, new))| {
                let name = if target == Some(SymbolId(i)) {
                    &expected
                } else {
                    &old.name
                };
                new.name != *name || old.kind != new.kind || old.span.file != new.span.file
            })
        || !before
            .references
            .iter()
            .map(|reference| reference.target)
            .eq(after.references.iter().map(|reference| reference.target))
        || !before
            .import_references
            .iter()
            .map(|reference| reference.target)
            .eq(after
                .import_references
                .iter()
                .map(|reference| reference.target))
    {
        return Err("The new name would change how a declaration or reference resolves.".into());
    }
    Ok(())
}

fn has_errors(resolved: &Resolved) -> bool {
    resolved
        .lesions
        .iter()
        .any(|lesion| lesion.severity == Severity::Error)
}
