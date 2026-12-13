use necrosis_diags::{FileId, Span};
use necrosis_infer::BindingTypes;
use necrosis_lsp::Hover;
use necrosis_resolve::query::Database;
use necrosis_resolve::{Resolved, SymbolId, Target};
use necrosis_syntax::lex;

use super::navigation;
use crate::cmd::doc::{doc_comments, signature_end};

pub(super) fn describe<'a>(
    db: &'a Database,
    resolved: &Resolved,
    binding_types: Option<&BindingTypes>,
    file: FileId,
    offset: u32,
) -> Option<Hover<'a>> {
    let text = db.source(file)?;
    let tokens = lex(file, text).tokens;
    let index = navigation::cursor_index(&tokens, offset)?;
    let cursor = &tokens[index];
    let target = navigation::target_at(db, resolved, &tokens, index)?;
    let contents = match target {
        Target::Symbol(id) => describe_symbol(db, resolved, binding_types, id)?,
        Target::Variant { tissue, ordinal } => {
            let definition = resolved.definitions.get(tissue.0)?;
            let variant = navigation::variant_declaration(resolved, tissue, ordinal)?;
            let spelling = slice(db, variant.span)?.trim();
            format!("{}::{spelling}", definition.name)
        }
        Target::Builtin(_) | Target::Module(_) => return None,
    };
    Some(Hover {
        text,
        span: cursor.span,
        contents,
    })
}

fn describe_symbol(
    db: &Database,
    resolved: &Resolved,
    binding_types: Option<&BindingTypes>,
    id: SymbolId,
) -> Option<String> {
    let definition = resolved.definitions.get(id.0)?;
    let span = definition.span;
    let node = definition
        .kind
        .and_then(|_| navigation::top_level(resolved, span));
    if let Some(node) = node {
        let source = db.source(span.file)?;
        let signature = slice(
            db,
            Span {
                end: signature_end(node, span.end),
                ..span
            },
        )?
        .trim_end();
        let docs = doc_comments(source, &lex(span.file, source).tokens, span.start);
        return Some(if docs.is_empty() {
            signature.to_owned()
        } else {
            format!("{signature}\n\n{docs}")
        });
    }
    let ty = binding_types?.get(id, &definition.name, span)?;
    Some(format!("{}: {}", definition.name, ty.display_in(resolved)))
}

fn slice(db: &Database, span: Span) -> Option<&str> {
    db.source(span.file)?
        .get(span.start as usize..span.end as usize)
}
