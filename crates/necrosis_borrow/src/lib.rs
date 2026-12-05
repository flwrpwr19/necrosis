//! Move, initialization, and borrow checking for Necrosis.

#![deny(unsafe_code)]

mod flow;
mod loans;
mod lower;
mod references;

use std::collections::BTreeMap;

use necrosis_diags::{Lesion, Severity, Span};
use necrosis_infer::{Inferred, Ty};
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
    let call_regions = call_regions(resolved, inferred);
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
                TomeItem::Rite(rite) | TomeItem::Culture(rite) => {
                    analyze_rite(rite, inferred, &constructors, &call_regions, &mut outcome);
                }
                TomeItem::ExternC(rite) if rite.body.is_some() => {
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

fn call_regions<'a>(resolved: &'a Resolved, inferred: &Inferred) -> lower::CallRegions<'a> {
    let mut signatures = BTreeMap::new();
    for (_, parsed) in &resolved.tomes {
        for item in &parsed.tome.items {
            let mut node = &item.node;
            while let TomeItem::Expose(inner) = node {
                node = &inner.node;
            }
            let TomeItem::Rite(rite) = node else { continue };
            if rite.body.is_some() {
                signatures.insert((lower::site(item.span), rite.name.as_str()), rite);
            }
        }
    }
    let mut calls = lower::CallRegions::new();
    for reference in &resolved.references {
        let Target::Symbol(id) = reference.target else {
            continue;
        };
        let definition = &resolved.definitions[id.0];
        let Some(rite) = signatures.get(&(lower::site(definition.span), definition.name.as_str()))
        else {
            continue;
        };
        if let Some(positions) = result_lenders(rite, inferred, inferred.symbol(id)) {
            calls
                .entry(lower::site(reference.span))
                .or_default()
                .insert(reference.path.as_slice(), positions);
        }
    }
    calls
}

fn result_lenders(
    rite: &RiteDecl,
    inferred: &Inferred,
    signature: Option<&Ty>,
) -> Option<Vec<usize>> {
    let positions: Vec<_> = match rite.ret.as_ref()? {
        Type::RegionRef { lifetime, .. } => rite
            .params
            .iter()
            .enumerate()
            .filter_map(|(index, param)| {
                matches!(&param.ty, Type::RegionRef { lifetime: input, .. }
                    if input == lifetime || input == "static")
                .then_some(index)
            })
            .collect(),
        Type::Ref { .. } => {
            let direct = rite
                .params
                .iter()
                .filter(|param| matches!(param.ty, Type::Ref { .. } | Type::RegionRef { .. }))
                .count();
            if direct != 1 {
                return None;
            }
            argument_lenders(inferred, signature?)?
        }
        _ if rite.generics.is_empty() => {
            let signature = signature?;
            let Ty::Function(_, result) = signature else {
                return None;
            };
            if !references::contains_reference(inferred, result) {
                return None;
            }
            argument_lenders(inferred, signature)?
        }
        _ => return None,
    };
    (!positions.is_empty()).then_some(positions)
}

fn argument_lenders(inferred: &Inferred, signature: &Ty) -> Option<Vec<usize>> {
    let Ty::Function(parameters, _) = signature else {
        return None;
    };
    // A checked callee can only return input loans. Unnamed result regions
    // can also refer to loans held inside aggregate parameters.
    Some(
        parameters
            .iter()
            .enumerate()
            .filter_map(|(index, param)| {
                references::contains_reference(inferred, param).then_some(index)
            })
            .collect(),
    )
}
