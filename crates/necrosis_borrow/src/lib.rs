//! Move, initialization, and borrow checking for Necrosis.

#![deny(unsafe_code)]

mod flow;
mod loans;
mod lower;

use necrosis_diags::{Lesion, Severity, Span};
use necrosis_infer::Inferred;
use necrosis_resolve::Resolved;
use necrosis_syntax::TomeItem;

/// The result of the move and initialization pass.
#[derive(Debug, Default)]
pub struct BorrowOutcome {
    pub lesions: Vec<Lesion>,
    pub deferred: Vec<Span>,
}

/// Analyze supported function bodies. The caller reports upstream diagnostics
/// separately. Bodies that cannot yet be lowered appear in `deferred`.
#[must_use]
pub fn check(resolved: &Resolved, inferred: &Inferred) -> BorrowOutcome {
    let mut outcome = BorrowOutcome::default();
    if resolved
        .lesions
        .iter()
        .chain(&inferred.lesions)
        .any(|lesion| lesion.severity == Severity::Error)
    {
        return outcome;
    }
    for (_, parsed) in &resolved.tomes {
        for item in &parsed.tome.items {
            let mut node = &item.node;
            while let TomeItem::Expose(inner) = node {
                node = &inner.node;
            }
            match node {
                TomeItem::Rite(rite) => match lower::lower(rite, inferred) {
                    Ok(graph) => {
                        flow::analyze(&graph, &mut outcome.lesions);
                        loans::analyze(&graph, &mut outcome.lesions);
                    }
                    Err(span) => outcome.deferred.push(span),
                },
                TomeItem::Vessel(_) => outcome.deferred.push(item.span),
                _ => {}
            }
        }
    }
    outcome
        .lesions
        .sort_by_key(|lesion| (lesion.span.file.0, lesion.span.start));
    outcome
}
