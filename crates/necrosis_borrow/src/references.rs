//! Detect reference-bearing tissues, including fields of named aggregates.

use std::collections::BTreeSet;

use necrosis_infer::{Inferred, Ty};

pub(crate) fn contains_reference(inferred: &Inferred, tissue: &Ty) -> bool {
    visit(inferred, tissue, &mut BTreeSet::new())
}

fn visit(inferred: &Inferred, ty: &Ty, active: &mut BTreeSet<usize>) -> bool {
    match ty {
        Ty::Ref { .. } => true,
        Ty::Option(inner)
        | Ty::Array(inner, _)
        | Ty::Owned(inner)
        | Ty::Vec(inner)
        | Ty::Set(inner)
        | Ty::Queue(inner)
        | Ty::Pulse(inner)
        | Ty::Slice(inner) => visit(inferred, inner, active),
        Ty::Result(left, right) | Ty::Map(left, right) => {
            visit(inferred, left, active) || visit(inferred, right, active)
        }
        Ty::Tuple(items) => items.iter().any(|item| visit(inferred, item, active)),
        Ty::Named(id, arguments) => {
            if arguments
                .iter()
                .any(|argument| visit(inferred, argument, active))
            {
                return true;
            }
            if !active.insert(id.0) {
                return false;
            }
            let carries = if inferred.is_enum(ty) {
                (0..)
                    .map_while(|index| inferred.variant_payload(ty, index))
                    .flatten()
                    .any(|payload| visit(inferred, &payload, active))
            } else {
                inferred.fields(ty).is_some_and(|fields| {
                    fields
                        .iter()
                        .any(|(_, field)| visit(inferred, field, active))
                })
            };
            active.remove(&id.0);
            carries
        }
        _ => false,
    }
}
