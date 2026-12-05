//! Graft obligations on generic rite instantiations.

use std::collections::BTreeMap;

use necrosis_diags::Span;
use necrosis_resolve::{query::SymbolKind, SymbolId, Target};
use necrosis_syntax::{GenericParam, Type};

use super::{
    methods::{substitute, Method},
    specialize, Checker,
};
use crate::Ty;

#[derive(Clone, PartialEq, Eq)]
pub(super) enum Bound {
    Graft(SymbolId, Vec<Ty>),
    Ord,
    Eq,
    Copy,
}

impl Bound {
    pub(super) fn apply_impl(&self, replacements: &BTreeMap<usize, Ty>) -> Self {
        match self {
            Self::Graft(id, args) => Self::Graft(
                *id,
                args.iter()
                    .map(|arg| substitute(arg, &mut |owner| replacements.get(&owner.0).cloned()))
                    .collect(),
            ),
            builtin => builtin.clone(),
        }
    }
    pub(super) fn specialize(self, owner: SymbolId, replacements: &BTreeMap<&str, Ty>) -> Self {
        match self {
            Self::Graft(id, args) => Self::Graft(
                id,
                args.iter()
                    .map(|arg| specialize(arg, owner, replacements))
                    .collect(),
            ),
            builtin => builtin,
        }
    }

    fn normalize(&self, solver: &crate::Solver) -> Self {
        match self {
            Self::Graft(id, args) => {
                Self::Graft(*id, args.iter().map(|arg| solver.normalize(arg)).collect())
            }
            builtin => builtin.clone(),
        }
    }
}

pub(super) struct Obligation {
    pub(super) ty: Ty,
    pub(super) bound: Bound,
    pub(super) span: Span,
}

impl Checker<'_> {
    pub(super) fn declare_impl_bounds(
        &mut self,
        parameters: &[GenericParam],
        span: Span,
    ) -> Option<()> {
        for parameter in parameters {
            if let Some(ty) = &parameter.bound {
                let bound = self.resolve_bound(ty, span)?;
                if let Some((index, _)) =
                    self.definitions.iter().enumerate().find(|(_, definition)| {
                        definition.span == span
                            && definition.kind.is_none()
                            && definition.name == parameter.name
                    })
                {
                    self.bounds.insert((index, parameter.name.clone()), bound);
                }
            }
        }
        Some(())
    }
    pub(super) fn declare_bounds(
        &mut self,
        owner: SymbolId,
        parameters: &[GenericParam],
        span: Span,
    ) -> Option<()> {
        for parameter in parameters {
            if let Some(ty) = &parameter.bound {
                let bound = self.resolve_bound(ty, span)?;
                self.bounds.insert((owner.0, parameter.name.clone()), bound);
            }
        }
        Some(())
    }

    pub(super) fn resolve_bound(&mut self, ty: &Type, span: Span) -> Option<Bound> {
        let Type::Named { path, args } = ty else {
            return self.invalid_bound(span);
        };
        match self.target(path, span) {
            Some(Target::Builtin("Ord")) if args.is_empty() => Some(Bound::Ord),
            Some(Target::Builtin("Eq")) if args.is_empty() => Some(Bound::Eq),
            Some(Target::Builtin("Copy")) if args.is_empty() => Some(Bound::Copy),
            Some(Target::Symbol(id)) if self.definitions[id.0].kind == Some(SymbolKind::Graft) => {
                let Some(contract) = self.graft_headers.get(&id.0) else {
                    return self.defer(span);
                };
                if args.len() != contract.generics.len() {
                    return self.invalid_bound(span);
                }
                let args = args
                    .iter()
                    .map(|arg| self.annotation(arg, span))
                    .collect::<Option<_>>()?;
                Some(Bound::Graft(id, args))
            }
            _ => self.invalid_bound(span),
        }
    }

    fn invalid_bound(&mut self, span: Span) -> Option<Bound> {
        self.type_lesion(
            "E213",
            span,
            "a generic bound must name a graft".into(),
            None,
        );
        None
    }

    pub(super) fn bound(&self, owner: SymbolId, name: &str) -> Option<Bound> {
        self.bounds.get(&(owner.0, name.to_owned())).cloned()
    }

    pub(super) fn supports_bound(&self, ty: &Ty, needed: &Bound) -> bool {
        self.supports_bound_inner(ty, needed, &mut Vec::new())
    }

    pub(super) fn supports_bound_inner(
        &self,
        ty: &Ty,
        needed: &Bound,
        visiting: &mut Vec<(Ty, Bound)>,
    ) -> bool {
        if let Ty::Parameter { owner, name } = ty {
            let actual = self.bound(*owner, name);
            if actual.as_ref() == Some(needed)
                || (*needed == Bound::Eq && actual == Some(Bound::Ord))
            {
                return true;
            }
        }
        match needed {
            Bound::Graft(graft, args) => {
                let entry = (ty.clone(), needed.clone());
                if visiting.len() >= 32 || visiting.contains(&entry) {
                    return false;
                }
                visiting.push(entry);
                let supported = self.implements_graft(ty, *graft, args, visiting);
                visiting.pop();
                supported
            }
            Bound::Ord => super::operators::ordered(ty),
            Bound::Eq => super::operators::equatable(ty),
            Bound::Copy => self.copy_status(ty) == Some(true),
        }
    }

    pub(super) fn has_graft_bound(&self, owner: SymbolId, parameter: &str) -> bool {
        matches!(self.bound(owner, parameter), Some(Bound::Graft(..)))
    }

    pub(super) fn check_bound_obligations(&mut self) {
        for obligation in std::mem::take(&mut self.obligations) {
            let ty = self.solver.normalize(&obligation.ty);
            let bound = obligation.bound.normalize(&self.solver);
            if matches!(ty, Ty::Var(_)) || (bound == Bound::Copy && self.copy_status(&ty).is_none())
            {
                self.deferred.push(obligation.span);
            } else if !self.supports_bound(&ty, &bound) {
                let (name, definition) = match obligation.bound {
                    Bound::Graft(id, _) => {
                        let definition = &self.definitions[id.0];
                        (definition.name.as_str(), Some(definition.span))
                    }
                    Bound::Ord => ("Ord", None),
                    Bound::Eq => ("Eq", None),
                    Bound::Copy => ("Copy", None),
                };
                self.type_lesion(
                    "E213",
                    obligation.span,
                    format!("tissue `{ty}` does not satisfy graft `{name}`"),
                    definition,
                );
            }
        }
    }

    pub(super) fn bound_method(
        &mut self,
        owner: SymbolId,
        parameter: &str,
        receiver: &Ty,
        name: &str,
        span: Span,
    ) -> Option<Method> {
        let Some(Bound::Graft(graft, arguments)) = self.bound(owner, parameter) else {
            return self.defer(span);
        };
        let Some(contract) = self.grafts.get(&graft.0) else {
            return self.defer(span);
        };
        let Some((signature, origin)) = contract.methods.get(name) else {
            self.type_lesion(
                "E213",
                span,
                format!("graft bound does not provide rite `{name}`"),
                Some(contract.span),
            );
            return None;
        };
        let replacements = contract
            .generics
            .iter()
            .map(String::as_str)
            .zip(arguments.iter().cloned())
            .chain([("Self", receiver.clone())])
            .chain(contract.associated.iter().map(|name| {
                (
                    name.as_str(),
                    Ty::Projection {
                        graft,
                        receiver: Box::new(receiver.clone()),
                        args: arguments.clone().into_boxed_slice(),
                        name: name.as_str().into(),
                    },
                )
            }))
            .collect();
        let Ty::Function(params, ret) = specialize(signature, graft, &replacements) else {
            unreachable!("graft rites are callable");
        };
        Some(Method {
            params,
            ret: *ret,
            span: *origin,
            impl_span: *origin,
        })
    }
}
