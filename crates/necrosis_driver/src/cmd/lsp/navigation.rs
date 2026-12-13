use necrosis_diags::{FileId, Span};
use necrosis_resolve::query::Database;
use necrosis_resolve::{Reference, Resolved, SymbolId, Target};
use necrosis_syntax::{interpolation_paths, lex, Token, TokenKind, TomeItem};

pub(super) fn definition(
    db: &Database,
    resolved: &Resolved,
    file: FileId,
    offset: u32,
) -> Option<Span> {
    let source = db.source(file)?;
    let tokens = lex(file, source).tokens;
    let index = tokens.partition_point(|token| token.span.end <= offset);
    let cursor = tokens.get(index)?;
    if cursor.kind != TokenKind::Ident || offset < cursor.span.start {
        return None;
    }

    // The resolver can report an enclosing statement span. Require the
    // corresponding tokens and references to agree before returning a jump.
    let mut candidates = resolved.references.iter().filter(|reference| {
        contains(reference.span, cursor.span)
            && spelling_start(&tokens, index, &reference.path).is_some()
    });
    let best = candidates
        .clone()
        .min_by_key(|reference| width(reference.span))?;
    if candidates.any(|other| width(other.span) == width(best.span) && other.target != best.target)
    {
        return None;
    }
    let uses = resolved
        .references
        .iter()
        .filter(|reference| reference.span == best.span && reference.path == best.path)
        .count();
    if spelling_count(&tokens, best, &cursor.text)? != uses {
        return None;
    }

    let span = match best.target {
        Target::Symbol(id) => {
            let definition = resolved.definitions.get(id.0)?;
            name_span(db, definition.span, &definition.name)?
        }
        Target::Module(file) => Span {
            file,
            start: 0,
            end: 0,
        },
        Target::Variant { tissue, ordinal } => variant_span(db, resolved, tissue, ordinal)?,
        Target::Builtin(_) => return None,
    };
    Some(span)
}

fn contains(outer: Span, inner: Span) -> bool {
    outer.file == inner.file && outer.start <= inner.start && outer.end >= inner.end
}

fn width(span: Span) -> u32 {
    span.end - span.start
}

fn spelling_count(tokens: &[Token], reference: &Reference, last: &str) -> Option<usize> {
    let start = tokens.partition_point(|token| token.span.start < reference.span.start);
    let mut count = 0;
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
            count += 1;
        }
    }
    Some(count)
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
        if name.starts_with("token.") {
            return qualified_start(tokens, end, name.split('.'), TokenKind::Dot);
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

fn name_span(db: &Database, span: Span, name: &str) -> Option<Span> {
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

fn variant_span(
    db: &Database,
    resolved: &Resolved,
    tissue: SymbolId,
    ordinal: usize,
) -> Option<Span> {
    let definition = resolved.definitions.get(tissue.0)?;
    let (_, parsed) = resolved
        .tomes
        .iter()
        .find(|(file, _)| *file == definition.span.file)?;
    let item = parsed
        .tome
        .items
        .iter()
        .find(|item| item.span == definition.span)?;
    let mut node = &item.node;
    while let TomeItem::Expose(inner) = node {
        node = &inner.node;
    }
    let TomeItem::Enum(declaration) = node else {
        return None;
    };
    let variant = declaration.variants.get(ordinal)?;
    name_span(db, variant.span, &variant.name)
}
