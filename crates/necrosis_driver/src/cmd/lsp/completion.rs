use necrosis_diags::{FileId, Span};
use necrosis_infer::{complete_methods, widget_properties};
use necrosis_lsp::Completion;
use necrosis_resolve::Resolved;
use necrosis_syntax::{lex, property_site, PropertySite, Token, TokenKind};

use super::Project;

pub(super) fn complete(project: &mut Project, file: FileId, offset: u32) -> Vec<Completion> {
    let Some(source) = project.db.source(file) else {
        return Vec::new();
    };
    let mut tokens = lex(file, source).tokens;
    tokens.pop(); // EOF is reinserted at the cursor when probing the grammar.
    let Some((span, index, next)) = fragment(source, &tokens, file, offset) else {
        return Vec::new();
    };
    if let Some(path) = token_path(source, &tokens, index, next, span) {
        let prefix: String = source[path.start as usize..offset as usize]
            .chars()
            .filter(|&ch| !horizontal_space(ch))
            .collect();
        let resolved = project.db.resolve(&project.modules);
        return resolved
            .visible_tokens(file)
            .into_keys()
            .filter(|name| name.starts_with(&prefix))
            .map(|name| Completion {
                span: path,
                label: name.to_owned(),
                replacement: name.to_owned(),
                kind: 21, // Constant
                detail: "Design token".into(),
            })
            .collect();
    }

    if matches!(&tokens[..index], [.., dot] if dot.kind == TokenKind::Dot) {
        let probe = method_probe(source, &tokens, span, next);
        let Some((mut snapshot, marker, call_end)) = probe else {
            return Vec::new();
        };
        let prefix = &source[span.start as usize..offset as usize];
        let resolve = |text: &str| project.db.with_source(file, text).resolve(&project.modules);
        let mut resolved = resolve(&snapshot);
        if let Some(brace) = tokens
            .get(next)
            .filter(|token| token.kind == TokenKind::RBrace)
        {
            let brace_start = call_end + (brace.span.start - span.end) as usize;
            if resolved.lesions.iter().any(|lesion| {
                lesion.span.file == file
                    && lesion.span.start as usize == brace_start
                    && lesion.code == "E003"
                    && lesion.message == "expected `;`, found `}`"
            }) {
                snapshot.insert(call_end, ';');
                resolved = resolve(&snapshot);
            }
        }
        return complete_methods(&resolved, file, &marker)
            .into_iter()
            .filter(|(name, _)| name.starts_with(prefix))
            .map(|(name, signature)| Completion {
                span,
                label: name.clone(),
                replacement: name,
                kind: 2, // Method
                detail: signature.display_in(&resolved).to_string(),
            })
            .collect();
    }

    let prefix = source[span.start as usize..offset as usize].to_owned();
    let suffix = tokens.split_off(index);
    let following = &suffix[next - index..];
    tokens.push(Token {
        kind: TokenKind::Eof,
        span: Span {
            end: span.start,
            ..span
        },
        text: String::new(),
    });
    let Some(site) = property_site(file, tokens) else {
        return Vec::new();
    };
    let resolved = project.db.resolve(&project.modules);
    properties(&resolved, span, &prefix, following, site)
}

/// Check a synthetic call in a separate snapshot. The original workspace
/// still contains the editor's exact text, including any incomplete syntax.
fn method_probe(
    source: &str,
    tokens: &[Token],
    span: Span,
    next: usize,
) -> Option<(String, String, usize)> {
    let following = tokens.get(next).map(|token| token.kind);
    if matches!(
        following,
        Some(TokenKind::Dot | TokenKind::PathSep | TokenKind::Colon)
    ) {
        return None;
    }
    let mut marker = "__necrosis_complete".to_owned();
    while source.contains(&marker) {
        marker.push('_');
    }
    let mut snapshot = source[..span.start as usize].to_owned();
    snapshot.push_str(&marker);
    if following != Some(TokenKind::LParen) {
        snapshot.push_str("()");
    }
    let call_end = snapshot.len();
    snapshot.push_str(&source[span.end as usize..]);
    if following.is_none() {
        let mut delimiters = Vec::new();
        for token in tokens {
            match token.kind {
                TokenKind::LParen => delimiters.push((TokenKind::RParen, ')')),
                TokenKind::LBrack => delimiters.push((TokenKind::RBrack, ']')),
                TokenKind::LBrace => delimiters.push((TokenKind::RBrace, '}')),
                TokenKind::RParen | TokenKind::RBrack | TokenKind::RBrace
                    if delimiters.pop().map(|(kind, _)| kind) != Some(token.kind) =>
                {
                    return None
                }
                _ => {}
            }
        }
        // Start any synthetic terminator on its own line after trailing comments.
        snapshot.push('\n');
        let mut terminated = false;
        for (_, closer) in delimiters.into_iter().rev() {
            if closer == '}' && !terminated {
                snapshot.push(';');
                terminated = true;
            }
            snapshot.push(closer);
        }
    }
    Some((snapshot, marker, call_end))
}

fn properties(
    resolved: &Resolved,
    span: Span,
    prefix: &str,
    following: &[Token],
    site: PropertySite,
) -> Vec<Completion> {
    let next = following.first().map(|token| token.kind);
    let has_colon = next == Some(TokenKind::Colon);
    let (widget, mut named, positional, constructor) = match site {
        PropertySite::Body { widget } => {
            if matches!(
                next,
                Some(TokenKind::Dot | TokenKind::PathSep | TokenKind::LParen | TokenKind::LBrace)
            ) {
                return Vec::new();
            }
            (widget, Vec::new(), false, false)
        }
        PropertySite::Arguments {
            widget,
            named,
            positional,
        } => {
            if !matches!(
                next,
                None | Some(
                    TokenKind::Colon | TokenKind::Comma | TokenKind::RParen | TokenKind::RBrace
                )
            ) {
                return Vec::new();
            }
            (widget, named, positional, true)
        }
    };
    if constructor {
        following_argument_names(following, &mut named);
    }
    let name = widget
        .as_ref()
        .and_then(|(name, start)| resolved.widget_name(span.file, *start, name));
    let mut properties = widget_properties(name, constructor, positional);
    properties.sort_unstable_by_key(|&(name, _)| name);
    properties
        .into_iter()
        .filter(|(name, _)| name.starts_with(prefix) && !named.iter().any(|used| used == name))
        .map(|(name, ty)| Completion {
            span,
            label: name.to_owned(),
            replacement: if has_colon {
                name.to_owned()
            } else {
                format!("{name}: ")
            },
            kind: 10, // Property
            detail: ty.to_string(),
        })
        .collect()
}

fn following_argument_names(tokens: &[Token], names: &mut Vec<String>) {
    let mut depth = 0;
    for (index, token) in tokens.iter().enumerate() {
        match token.kind {
            TokenKind::LParen | TokenKind::LBrack | TokenKind::LBrace => depth += 1,
            TokenKind::RParen | TokenKind::RBrack | TokenKind::RBrace if depth == 0 => break,
            TokenKind::RParen | TokenKind::RBrack | TokenKind::RBrace => depth -= 1,
            TokenKind::Comma if depth == 0 => {
                if let [name, colon, ..] = &tokens[index + 1..] {
                    if name.kind == TokenKind::Ident && colon.kind == TokenKind::Colon {
                        names.push(name.text.clone());
                    }
                }
            }
            _ => {}
        }
    }
}

/// The identifier touching the cursor and the token indices around it,
/// or an empty span when the cursor is between tokens.
fn fragment(
    source: &str,
    tokens: &[Token],
    file: FileId,
    offset: u32,
) -> Option<(Span, usize, usize)> {
    let index = tokens.partition_point(|token| token.span.start < offset);
    if let Some(previous) = index.checked_sub(1).and_then(|i| tokens.get(i)) {
        if previous.kind == TokenKind::Ident && previous.span.end >= offset {
            return Some((previous.span, index - 1, index));
        }
        if previous.span.end > offset
            || previous.kind == TokenKind::Doc && previous.span.end == offset
        {
            return None;
        }
    }
    let gap_start = index.checked_sub(1).map_or(0, |i| tokens[i].span.end);
    let gap = &source[gap_start as usize..offset as usize];
    // The lexer skips ordinary comments. A marker in the gap only appears
    // as a token when it is outside a comment or unterminated literal.
    if !gap.trim().is_empty()
        && !lex(file, &format!("{gap}x"))
            .tokens
            .first()
            .is_some_and(|token| {
                token.kind == TokenKind::Ident && token.span.start as usize == gap.len()
            })
    {
        return None;
    }
    if let Some(token) = tokens.get(index).filter(|token| token.span.start == offset) {
        if token.kind == TokenKind::Ident {
            return Some((token.span, index, index + 1));
        }
        if matches!(
            token.kind,
            TokenKind::Doc | TokenKind::Str | TokenKind::Char
        ) {
            return None;
        }
    }
    Some((
        Span {
            file,
            start: offset,
            end: offset,
        },
        index,
        index,
    ))
}

fn horizontal_space(ch: char) -> bool {
    matches!(ch, ' ' | '\t')
}

fn token_path(
    source: &str,
    tokens: &[Token],
    mut index: usize,
    mut next: usize,
    mut path: Span,
) -> Option<Span> {
    let has_only_space = |start: u32, end: u32| {
        source[start as usize..end as usize]
            .chars()
            .all(horizontal_space)
    };
    loop {
        let [.., name, dot] = &tokens[..index] else {
            return None;
        };
        if dot.kind != TokenKind::Dot
            || !has_only_space(name.span.end, dot.span.start)
            || !has_only_space(dot.span.end, path.start)
        {
            return None;
        }
        path.start = name.span.start;
        index -= 2;
        match name.kind {
            TokenKind::Token => break,
            TokenKind::Ident => {}
            _ => return None,
        }
    }
    while let [dot, name, ..] = &tokens[next..] {
        if dot.kind != TokenKind::Dot
            || name.kind != TokenKind::Ident
            || !has_only_space(path.end, dot.span.start)
            || !has_only_space(dot.span.end, name.span.start)
        {
            break;
        }
        path.end = name.span.end;
        next += 2;
    }
    Some(path)
}
