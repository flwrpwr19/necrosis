use necrosis_diags::Span;
use necrosis_resolve::SymbolId;
use necrosis_syntax::{EnumDecl, TomeItem};

use super::{specialize, Checker};
use crate::Ty;

pub(super) struct Variant {
    pub(super) name: String,
    pub(super) payload: Vec<Ty>,
    pub(super) span: Span,
}

impl Checker<'_> {
    pub(super) fn register_enum(&mut self, item: &TomeItem, outer: Span) {
        match item {
            TomeItem::Expose(inner) => self.register_enum(&inner.node, outer),
            TomeItem::Enum(decl) => {
                if let Some(id) = self.declaration(&decl.name, outer) {
                    self.generic_names.insert(
                        id.0,
                        decl.generics
                            .iter()
                            .map(|param| param.name.clone())
                            .collect(),
                    );
                    self.enums.insert(id.0, None);
                }
            }
            _ => {}
        }
    }

    pub(super) fn declare_enum(&mut self, decl: &EnumDecl, outer: Span) {
        let Some(owner) = self.declaration(&decl.name, outer) else {
            return;
        };
        if decl.generics.iter().any(|param| param.bound.is_some()) {
            self.deferred.push(outer);
            return;
        }
        self.active_generic_owner = Some(owner);
        let variants = decl
            .variants
            .iter()
            .map(|variant| {
                let payload = variant
                    .payload
                    .iter()
                    .map(|ty| self.annotation(ty, variant.span))
                    .collect::<Option<_>>()?;
                Some(Variant {
                    name: variant.name.clone(),
                    payload,
                    span: variant.span,
                })
            })
            .collect::<Option<_>>();
        self.active_generic_owner = None;
        self.enums.insert(owner.0, variants);
    }

    pub(super) fn enum_variant(
        &mut self,
        owner: SymbolId,
        ordinal: usize,
        span: Span,
    ) -> Option<(Ty, Span)> {
        let Some(variant) = self
            .enums
            .get(&owner.0)
            .and_then(Option::as_ref)
            .and_then(|variants| variants.get(ordinal))
        else {
            return self.defer(span);
        };
        let names = &self.generic_names[&owner.0];
        let args = names
            .iter()
            .map(|_| self.solver.fresh())
            .collect::<Vec<_>>();
        let replacements = names
            .iter()
            .map(String::as_str)
            .zip(args.iter().cloned())
            .collect();
        let payload = variant
            .payload
            .iter()
            .map(|ty| specialize(ty, owner, &replacements))
            .collect();
        let result = Ty::Named(owner, args);
        let ty = if variant.payload.is_empty() {
            result
        } else {
            Ty::Function(payload, Box::new(result))
        };
        Some((ty, variant.span))
    }
}
