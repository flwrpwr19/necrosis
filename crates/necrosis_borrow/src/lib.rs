//! Move, initialization, and borrow checking for Necrosis.

#![deny(unsafe_code)]

mod flow;
mod loans;
mod lower;

use std::collections::BTreeMap;

use necrosis_diags::{Lesion, Severity, Span};
use necrosis_infer::Inferred;
use necrosis_resolve::{Resolved, Target};
use necrosis_syntax::{RiteDecl, TomeItem, Type};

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
    let mut constructors = lower::ConstructorSites::new();
    let call_regions = call_regions(resolved);
    for reference in &resolved.references {
        if matches!(
            reference.target,
            Target::Variant { .. } | Target::Builtin("Some" | "Ok" | "Err")
        ) {
            constructors
                .entry(lower::site(reference.span))
                .or_default()
                .insert(reference.path.as_slice());
        }
    }
    for (_, parsed) in &resolved.tomes {
        for item in &parsed.tome.items {
            let mut node = &item.node;
            while let TomeItem::Expose(inner) = node {
                node = &inner.node;
            }
            match node {
                TomeItem::Rite(rite) => {
                    analyze_rite(rite, inferred, &constructors, &call_regions, &mut outcome);
                }
                TomeItem::Vessel(_) => outcome.deferred.push(item.span),
                TomeItem::Impl(block) => {
                    for rite in &block.rites {
                        analyze_rite(rite, inferred, &constructors, &call_regions, &mut outcome);
                    }
                }
                _ => {}
            }
        }
    }
    outcome
        .lesions
        .sort_by_key(|lesion| (lesion.span.file.0, lesion.span.start));
    outcome
}

fn analyze_rite(
    rite: &RiteDecl,
    inferred: &Inferred,
    constructors: &lower::ConstructorSites<'_>,
    call_regions: &lower::CallRegions<'_>,
    outcome: &mut BorrowOutcome,
) {
    match lower::lower(rite, inferred, constructors, call_regions) {
        Ok(graph) => {
            flow::analyze(&graph, &mut outcome.lesions);
            loans::analyze(&graph, &mut outcome.lesions);
        }
        Err(span) => outcome.deferred.push(span),
    }
}

fn call_regions(resolved: &Resolved) -> lower::CallRegions<'_> {
    let mut signatures = BTreeMap::new();
    for (_, parsed) in &resolved.tomes {
        for item in &parsed.tome.items {
            let mut node = &item.node;
            while let TomeItem::Expose(inner) = node {
                node = &inner.node;
            }
            let TomeItem::Rite(rite) = node else { continue };
            if let Some(positions) = result_lenders(rite) {
                signatures.insert((lower::site(item.span), rite.name.as_str()), positions);
            }
        }
    }
    let mut calls = lower::CallRegions::new();
    for reference in &resolved.references {
        let Target::Symbol(id) = reference.target else {
            continue;
        };
        let definition = &resolved.definitions[id.0];
        if let Some(positions) =
            signatures.get(&(lower::site(definition.span), definition.name.as_str()))
        {
            calls
                .entry(lower::site(reference.span))
                .or_default()
                .insert(reference.path.as_slice(), positions.clone());
        }
    }
    calls
}

fn result_lenders(rite: &RiteDecl) -> Option<Vec<usize>> {
    let positions: Vec<_> = match rite.ret.as_ref()? {
        Type::RegionRef { lifetime, .. } => rite
            .params
            .iter()
            .enumerate()
            .filter_map(|(index, param)| {
                matches!(&param.ty, Type::RegionRef { lifetime: input, .. } if input == lifetime)
                    .then_some(index)
            })
            .collect(),
        Type::Ref { .. } => {
            let references = rite
                .params
                .iter()
                .enumerate()
                .filter_map(|(index, param)| {
                    matches!(param.ty, Type::Ref { .. } | Type::RegionRef { .. }).then_some(index)
                })
                .collect::<Vec<_>>();
            if references.len() == 1 {
                references
            } else {
                return None;
            }
        }
        _ => return None,
    };
    (!positions.is_empty()).then_some(positions)
}
