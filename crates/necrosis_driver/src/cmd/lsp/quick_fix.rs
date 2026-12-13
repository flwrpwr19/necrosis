use necrosis_diags::{Lesion, Severity, Span};
use necrosis_lsp::{Buffer, QuickFix, RenameFile};
use necrosis_syntax::{lex, Token, TokenKind};

use super::{diagnose, local_path, open_files, rename, Context, Project};

pub(super) fn actions(
    project: &Project,
    range: Span,
    uri: &str,
    buffers: &[Buffer<'_>],
) -> Vec<QuickFix> {
    let Some(source) = project.db.source(range.file) else {
        return Vec::new();
    };
    let context = Context::classify(uri, local_path(uri).as_deref());
    if !rename::editable(&context, uri) {
        return Vec::new();
    }
    let files = open_files(buffers);
    project
        .action_diagnostics
        .get(&range.file.0)
        .into_iter()
        .flatten()
        .filter(|lesion| lesion.span.start <= range.end && range.start <= lesion.span.end)
        .filter_map(|lesion| {
            if lesion.code == "E303" {
                let tokens = tokens_at(source, lesion.span)?;
                let name = tokens
                    .iter()
                    .skip_while(|token| token.kind != TokenKind::Vessel)
                    .skip(1)
                    .find(|token| token.kind != TokenKind::Mut)?;
                if name.kind != TokenKind::Ident {
                    return None;
                }
                let offset = lesion.span.start + name.span.start;
                let replacement = format!("_{}", name.text);
                return Some(QuickFix {
                    title: format!("Rename `{}` to `{replacement}`", name.text),
                    files: rename::edits(&context, &files, uri, offset, &replacement).ok()?,
                    replacement,
                });
            }
            let (span, title, replacement) = match lesion.code.as_str() {
                "E205" => {
                    let fix = missing_field(project, source, lesion)?;
                    fixes_diagnostic(project, source, lesion, fix.0, &fix.2).then_some(fix)?
                }
                "W8001" => contrast(project, source, lesion)?,
                _ => return None,
            };
            Some(QuickFix {
                title,
                files: vec![RenameFile {
                    uri: uri.to_owned(),
                    text: source.to_owned(),
                    spans: vec![span],
                }],
                replacement,
            })
        })
        .collect()
}

fn tokens_at(source: &str, span: Span) -> Option<Vec<Token>> {
    let slice = source.get(span.start as usize..span.end as usize)?;
    Some(lex(span.file, slice).tokens)
}

fn missing_field(
    project: &Project,
    source: &str,
    lesion: &Lesion,
) -> Option<(Span, String, String)> {
    let (field, record) = lesion
        .message
        .strip_prefix("missing field `")?
        .split_once("` in `")?;
    let record = record.strip_suffix('`')?;
    let origin = *lesion.reckoning.first()?;
    let declaration = tokens_at(project.db.source(origin.file)?, origin)?;
    let [name, colon, ty, end, ..] = declaration.as_slice() else {
        return None;
    };
    if name.text != field
        || colon.kind != TokenKind::Colon
        || ty.kind != TokenKind::Ident
        || !matches!(end.kind, TokenKind::Comma | TokenKind::Eof)
    {
        return None;
    }
    let value = match ty.text.as_str() {
        "int" | "uint" => "0",
        "float" => "0.0",
        "bool" => "false",
        "str" => "\"\"",
        "char" => "' '",
        "length" => "0px",
        "duration" => "0ms",
        "color" => "#000000",
        _ => return None,
    };
    let tokens = tokens_at(source, lesion.span)?;
    let mut openings = tokens.windows(2).enumerate().filter_map(|(index, pair)| {
        (pair[0].kind == TokenKind::Ident
            && pair[0].text == record
            && pair[1].kind == TokenKind::LBrace)
            .then_some(index + 1)
    });
    let opening = openings.next()?;
    if openings.next().is_some() {
        return None;
    }
    let mut depth = 0;
    let closing = tokens[opening..].iter().position(|token| {
        match token.kind {
            TokenKind::LBrace => depth += 1,
            TokenKind::RBrace => depth -= 1,
            _ => {}
        }
        depth == 0
    })? + opening;
    let previous = &tokens[closing - 1];
    let offset = lesion.span.start + previous.span.end;
    let separator = if matches!(previous.kind, TokenKind::LBrace | TokenKind::Comma) {
        ""
    } else {
        ","
    };
    let padding = if previous.kind == TokenKind::LBrace {
        " "
    } else {
        ""
    };
    let replacement = format!("{separator} {field}: {value}{padding}");
    Some((
        Span {
            start: offset,
            end: offset,
            ..lesion.span
        },
        format!("Add `{field}: {value}`"),
        replacement,
    ))
}

fn color_literal(source: &str, span: Span) -> Option<(Span, u32)> {
    let tokens = tokens_at(source, span)?;
    if !matches!(
        tokens.as_slice(),
        [
            Token {
                kind: TokenKind::Token,
                ..
            },
            ..
        ] | [
            Token {
                kind: TokenKind::Ident,
                ..
            },
            Token {
                kind: TokenKind::Assign,
                ..
            },
            ..
        ]
    ) {
        return None;
    }
    let mut colors = tokens
        .iter()
        .take_while(|token| token.kind != TokenKind::LBrace)
        .filter(|token| token.kind == TokenKind::Color);
    let literal = colors.next()?;
    if colors.next().is_some() {
        return None;
    }
    let value = literal.color_value()?;
    let start = span.start + literal.span.start;
    let end = span.start + literal.span.end;
    Some((Span { start, end, ..span }, value))
}

fn contrast(project: &Project, source: &str, lesion: &Lesion) -> Option<(Span, String, String)> {
    let (span, _) = color_literal(source, lesion.span)?;
    let origin = *lesion.reckoning.first()?;
    if origin == lesion.span {
        return None;
    }
    let (_, against) = color_literal(project.db.source(origin.file)?, origin)?;
    let mut candidates = ["#000000", "#FFFFFF"];
    if necrosis_lint::contrast_ratio(0, against)
        < necrosis_lint::contrast_ratio(0x00FF_FFFF, against)
    {
        candidates.reverse();
    }
    let value = candidates
        .into_iter()
        .find(|value| fixes_diagnostic(project, source, lesion, span, value))?;
    Some((
        span,
        format!("Use `{value}` for higher contrast"),
        value.into(),
    ))
}

fn fixes_diagnostic(
    project: &Project,
    source: &str,
    target: &Lesion,
    span: Span,
    replacement: &str,
) -> bool {
    let mut edited = source.to_owned();
    edited.replace_range(span.start as usize..span.end as usize, replacement);
    let mut db = project.db.with_source(span.file, &edited);
    let (after, _) = diagnose(&mut db, &project.modules);
    let key = |lesion: &Lesion| {
        (
            lesion.span.file.0,
            lesion.code.clone(),
            lesion.message.clone(),
        )
    };
    let mut before = std::collections::BTreeMap::new();
    for lesion in project.action_diagnostics.values().flatten() {
        *before.entry(key(lesion)).or_insert(0usize) += 1;
    }
    let target_key = key(target);
    let Some(count) = before.get_mut(&target_key) else {
        return false;
    };
    *count -= 1;
    after
        .iter()
        .filter(|lesion| {
            lesion.severity == Severity::Error || target.code == "W8001" && lesion.code == "W8001"
        })
        .all(|lesion| {
            before.get_mut(&key(lesion)).is_some_and(|remaining| {
                if *remaining == 0 {
                    return false;
                }
                *remaining -= 1;
                true
            })
        })
}
