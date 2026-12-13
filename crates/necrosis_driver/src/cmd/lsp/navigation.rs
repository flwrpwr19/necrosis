use std::collections::BTreeMap;

use necrosis_diags::{FileId, Span};
use necrosis_resolve::query::Database;
use necrosis_resolve::{Reference, Resolved, SymbolId, Target};
use necrosis_syntax::{interpolation_paths, lex, Token, TokenKind, TomeItem, VariantDecl};

pub(super) fn definition(
    db: &Database,
    resolved: &Resolved,
    file: FileId,
    offset: u32,
) -> Option<Span> {
    let source = db.source(file)?;
    let tokens = lex(file, source).tokens;
    let index = cursor_index(&tokens, offset)?;
    let target = reference_at(resolved, &tokens, index)?.target;
    declaration_span(db, resolved, target)
}

fn declaration_span(db: &Database, resolved: &Resolved, target: Target) -> Option<Span> {
    let span = match target {
        Target::Symbol(id) => {
            let definition = resolved.definitions.get(id.0)?;
            name_span(db, definition.span, &definition.name)?
        }
        Target::Module(file) => Span {
            file,
            start: 0,
            end: 0,
        },
        Target::Variant { tissue, ordinal } => {
            let variant = variant_declaration(resolved, tissue, ordinal)?;
            name_span(db, variant.span, &variant.name)?
        }
        Target::Builtin(_) => return None,
    };
    Some(span)
}

pub(super) fn references(
    db: &Database,
    resolved: &Resolved,
    file: FileId,
    offset: u32,
    include_declaration: bool,
) -> Vec<Span> {
    let Some(text) = db.source(file) else {
        return Vec::new();
    };
    let tokens = lex(file, text).tokens;
    let Some(target) =
        cursor_index(&tokens, offset).and_then(|index| target_at(db, resolved, &tokens, index))
    else {
        return Vec::new();
    };
    if matches!(target, Target::Builtin(_)) {
        return Vec::new();
    }

    let mut found = reference_spans(db, resolved, target, false).unwrap_or_default();
    if include_declaration {
        found.extend(declaration_span(db, resolved, target));
    }
    found.sort_by_key(|span| (span.file.0, span.start, span.end));
    found.dedup();
    found
}

pub(super) fn reference_spans(
    db: &Database,
    resolved: &Resolved,
    target: Target,
    require_complete: bool,
) -> Option<Vec<Span>> {
    // Count same-spelled references at each resolver site. A site with
    // conflicting targets cannot be mapped to individual tokens reliably.
    let mut sites = BTreeMap::new();
    for reference in all_references(resolved).filter(|reference| reference.target == target) {
        sites
            .entry(site_key(reference))
            .and_modify(|(_, count)| *count += 1)
            .or_insert((reference, 1));
    }
    for reference in all_references(resolved).filter(|reference| reference.target != target) {
        if sites.remove(&site_key(reference)).is_some() && require_complete {
            return None;
        }
    }
    let mut found = Vec::new();
    let mut current_file = None;
    let mut tokens = Vec::new();
    for (reference, count) in sites.into_values() {
        if Some(reference.span.file) != current_file {
            let source = db.source(reference.span.file)?;
            current_file = Some(reference.span.file);
            tokens = lex(reference.span.file, source).tokens;
        }
        let before = found.len();
        if for_each_spelling(&tokens, reference, |span| found.push(span)).is_none()
            || found.len() - before != count
        {
            if require_complete {
                return None;
            }
            found.truncate(before);
        }
    }
    Some(found)
}

fn site_key(reference: &Reference) -> (u32, u32, u32, &[String]) {
    (
        reference.span.file.0,
        reference.span.start,
        reference.span.end,
        &reference.path,
    )
}

fn all_references(resolved: &Resolved) -> impl Iterator<Item = &Reference> + Clone {
    resolved
        .references
        .iter()
        .chain(&resolved.import_references)
}

pub(super) fn target_at(
    db: &Database,
    resolved: &Resolved,
    tokens: &[Token],
    index: usize,
) -> Option<Target> {
    reference_at(resolved, tokens, index)
        .map(|reference| reference.target)
        .or_else(|| declaration_at(db, resolved, &tokens[index]).map(Target::Symbol))
        .or_else(|| variant_at(db, resolved, &tokens[index]))
}

pub(super) fn cursor_index(tokens: &[Token], offset: u32) -> Option<usize> {
    let index = tokens.partition_point(|token| token.span.end <= offset);
    let token = tokens.get(index)?;
    (token.kind == TokenKind::Ident && offset >= token.span.start).then_some(index)
}

fn reference_at<'a>(
    resolved: &'a Resolved,
    tokens: &[Token],
    index: usize,
) -> Option<&'a Reference> {
    let cursor = &tokens[index];
    // The resolver can report an enclosing statement span. Require the
    // corresponding tokens and references to agree before returning a jump.
    let mut candidates = all_references(resolved).filter(|reference| {
        contains(reference.span, cursor.span)
            && spelling_start(tokens, index, &reference.path).is_some()
    });
    let best = candidates
        .clone()
        .min_by_key(|reference| width(reference.span))?;
    if candidates.any(|other| width(other.span) == width(best.span) && other.target != best.target)
    {
        return None;
    }
    let uses = all_references(resolved)
        .filter(|reference| reference.span == best.span && reference.path == best.path)
        .count();
    let mut spellings = 0;
    for_each_spelling(tokens, best, |_| spellings += 1)?;
    if spellings != uses {
        return None;
    }

    Some(best)
}

pub(super) fn contains(outer: Span, inner: Span) -> bool {
    outer.file == inner.file && outer.start <= inner.start && outer.end >= inner.end
}

fn width(span: Span) -> u32 {
    span.end - span.start
}

fn for_each_spelling(
    tokens: &[Token],
    reference: &Reference,
    mut found: impl FnMut(Span),
) -> Option<()> {
    let start = tokens.partition_point(|token| token.span.start < reference.span.start);
    let last = reference.path.last()?.rsplit('.').next()?;
    for index in start..tokens.len() {
        let token = &tokens[index];
        if token.span.end > reference.span.end {
            break;
        }
        // Interpolation references share a span but are not identifier tokens.
        if token.kind == TokenKind::Str
            && interpolation_paths(&token.text)
                .is_ok_and(|paths| paths.iter().any(|path| path.first() == Some(&last)))
        {
            return None;
        }
        if spelling_start(tokens, index, &reference.path).is_some_and(|first| first >= start) {
            found(token.span);
        }
    }
    Some(())
}

fn name(token: &Token) -> Option<&str> {
    match token.kind {
        TokenKind::Ident => Some(&token.text),
        TokenKind::Token => Some("token"),
        _ => None,
    }
}

fn spelling_start(tokens: &[Token], end: usize, path: &[String]) -> Option<usize> {
    if let [name] = path {
        if let Some(style) = name.strip_prefix("token.") {
            return qualified_start(tokens, end, name.split('.'), TokenKind::Dot).or_else(|| {
                let start = qualified_start(tokens, end, style.split('.'), TokenKind::Dot)?;
                let marker = tokens.get(start.checked_sub(1)?)?;
                (marker.kind == TokenKind::Ident && marker.text == "style").then_some(start)
            });
        }
    }
    qualified_start(
        tokens,
        end,
        path.iter().map(String::as_str),
        TokenKind::PathSep,
    )
}

fn qualified_start<'a>(
    tokens: &[Token],
    end: usize,
    mut names: impl DoubleEndedIterator<Item = &'a str>,
    separator: TokenKind,
) -> Option<usize> {
    let mut index = end;
    if tokens
        .get(end + 1)
        .is_some_and(|token| token.kind == separator)
    {
        return None;
    }
    let token = tokens.get(index)?;
    if name(token)? != names.next_back()? {
        return None;
    }
    for part in names.rev() {
        let sep = tokens.get(index.checked_sub(1)?)?;
        index = index.checked_sub(2)?;
        let token = tokens.get(index)?;
        if sep.kind != separator || name(token)? != part {
            return None;
        }
    }
    let preceded_by_member = index
        .checked_sub(1)
        .and_then(|prev| tokens.get(prev))
        .is_some_and(|token| matches!(token.kind, TokenKind::PathSep | TokenKind::Dot));
    (!preceded_by_member).then_some(index)
}

pub(super) fn name_span(db: &Database, span: Span, name: &str) -> Option<Span> {
    let source = db
        .source(span.file)?
        .get(span.start as usize..span.end as usize)?;
    let tokens = lex(span.file, source).tokens;
    if let Some(path) = name.strip_prefix("token.") {
        return tokens
            .iter()
            .enumerate()
            .find_map(|(index, token)| {
                let first = qualified_start(&tokens, index, path.split('.'), TokenKind::Dot)?;
                Some(Span {
                    file: span.file,
                    start: span.start + tokens[first].span.start,
                    end: span.start + token.span.end,
                })
            })
            .or(Some(span));
    }
    Some(
        tokens
            .iter()
            .find(|token| token.kind == TokenKind::Ident && token.text == name)
            .map_or(span, |token| Span {
                file: span.file,
                start: span.start + token.span.start,
                end: span.start + token.span.end,
            }),
    )
}

pub(super) fn variant_declaration(
    resolved: &Resolved,
    tissue: SymbolId,
    ordinal: usize,
) -> Option<&VariantDecl> {
    let definition = resolved.definitions.get(tissue.0)?;
    let TomeItem::Enum(declaration) = top_level(resolved, definition.span)? else {
        return None;
    };
    declaration.variants.get(ordinal)
}

pub(super) fn top_level(resolved: &Resolved, span: Span) -> Option<&TomeItem> {
    let (_, parsed) = resolved.tomes.iter().find(|(file, _)| *file == span.file)?;
    let item = parsed.tome.items.iter().find(|item| item.span == span)?;
    let mut node = &item.node;
    while let TomeItem::Expose(inner) = node {
        node = &inner.node;
    }
    Some(node)
}

fn variant_at(db: &Database, resolved: &Resolved, cursor: &Token) -> Option<Target> {
    resolved
        .definitions
        .iter()
        .enumerate()
        .find_map(|(index, definition)| {
            if !contains(definition.span, cursor.span) {
                return None;
            }
            let TomeItem::Enum(declaration) = top_level(resolved, definition.span)? else {
                return None;
            };
            declaration
                .variants
                .iter()
                .enumerate()
                .find_map(|(ordinal, variant)| {
                    if variant.name != cursor.text || !contains(variant.span, cursor.span) {
                        return None;
                    }
                    let name = name_span(db, variant.span, &variant.name)?;
                    (name == cursor.span).then_some(Target::Variant {
                        tissue: SymbolId(index),
                        ordinal,
                    })
                })
        })
}

fn declaration_at(db: &Database, resolved: &Resolved, cursor: &Token) -> Option<SymbolId> {
    resolved
        .definitions
        .iter()
        .enumerate()
        .filter(|(_, definition)| {
            contains(definition.span, cursor.span)
                && (definition.name == cursor.text
                    || definition
                        .name
                        .strip_prefix("token.")
                        .is_some_and(|path| path.rsplit('.').next() == Some(cursor.text.as_str())))
        })
        .filter_map(|(index, definition)| {
            let name = name_span(db, definition.span, &definition.name)?;
            (name.end - name.start < definition.span.end - definition.span.start
                || name == cursor.span)
                .then_some((index, name))
        })
        .filter(|(_, name)| contains(*name, cursor.span))
        .min_by_key(|(_, name)| name.end - name.start)
        .map(|(index, _)| SymbolId(index))
}
