//! Validate structural Copy derivations and retain their generic requirements.

use std::collections::{BTreeMap, BTreeSet};

use necrosis_diags::Span;
use necrosis_resolve::{Resolved, SymbolId, Target};
use necrosis_syntax::{TomeItem, Type};

use super::{bounds::Bound, Checker, Inferred};
use crate::Ty;

pub(super) type Rules = BTreeMap<usize, Vec<usize>>;

impl Inferred {
    /// Return whether a type can be copied. An unresolved inference variable
    /// yields no result, so ownership checking can report partial coverage.
    #[must_use]
    pub fn is_copy(&self, ty: &Ty) -> Option<bool> {
        is_copy(ty, &self.copy_rules, &|owner, name| {
            self.copy_parameters
                .get(&owner.0)
                .is_some_and(|names| names.contains(name))
        })
    }
}

impl Checker<'_> {
    pub(super) fn copy_status(&self, ty: &Ty) -> Option<bool> {
        is_copy(ty, &self.copy_rules, &|owner, name| {
            self.bound(owner, name) == Some(Bound::Copy)
        })
    }

    pub(super) fn derive_copy_rules(&mut self, resolved: &Resolved) -> Rules {
        let mut requested = BTreeMap::new();
        for (_, parsed) in &resolved.tomes {
            for item in &parsed.tome.items {
                let mut node = &item.node;
                let span = item.span;
                while let TomeItem::Expose(inner) = node {
                    node = &inner.node;
                }
                if let TomeItem::DeriveCopy(ty) = node {
                    if let Some(owner) = self.copy_target(ty, span) {
                        match requested.entry(owner.0) {
                            std::collections::btree_map::Entry::Occupied(previous) => self
                                .type_lesion(
                                    "E202",
                                    span,
                                    "duplicate Copy derivation".into(),
                                    Some(*previous.get()),
                                ),
                            std::collections::btree_map::Entry::Vacant(slot) => {
                                slot.insert(span);
                            }
                        }
                    }
                }
            }
        }

        let mut deriver = Deriver {
            checker: self,
            requested: &requested,
            active: BTreeSet::new(),
            cached: BTreeMap::new(),
        };
        let mut errors = Vec::new();
        let mut rules = Rules::new();
        for (&id, &span) in &requested {
            match deriver.rule(SymbolId(id)) {
                Ok(required) => {
                    rules.insert(id, required);
                }
                Err(origin) => errors.push((id, span, origin)),
            }
        }
        for (id, span, origin) in errors {
            let name = &self.definitions[id].name;
            self.type_lesion(
                "E202",
                span,
                format!("cannot derive Copy for `{name}`: a field or payload is not Copy"),
                Some(origin),
            );
        }
        rules
    }

    fn copy_target(&mut self, ty: &Type, span: Span) -> Option<SymbolId> {
        if let Type::Named { path, args } = ty {
            if let Some(Target::Symbol(owner)) = self.target(path, span) {
                let definition = &self.definitions[owner.0];
                if (self.records.contains_key(&owner.0) || self.enums.contains_key(&owner.0))
                    && args.is_empty()
                    && definition.span.file == span.file
                {
                    return Some(owner);
                }
                self.type_lesion(
                    "E202",
                    span,
                    "derive Copy requires a local record or enum declaration name".into(),
                    Some(definition.span),
                );
                return None;
            }
        }
        self.type_lesion(
            "E202",
            span,
            "derive Copy requires a local record or enum declaration name".into(),
            None,
        );
        None
    }
}

fn is_copy(
    ty: &Ty,
    rules: &Rules,
    copy_parameter: &impl Fn(SymbolId, &str) -> bool,
) -> Option<bool> {
    match ty {
        Ty::Var(_) => None,
        Ty::Parameter { owner, name } => Some(copy_parameter(*owner, name)),
        Ty::Named(owner, args) => {
            let Some(required) = rules.get(&owner.0) else {
                return Some(false);
            };
            required.iter().try_fold(true, |copy, &index| {
                Some(is_copy(args.get(index)?, rules, copy_parameter)? && copy)
            })
        }
        ty if structural(ty) => ty.children().try_fold(true, |copy, field| {
            Some(is_copy(field, rules, copy_parameter)? && copy)
        }),
        ty => Some(copy_leaf(ty)),
    }
}

struct Deriver<'a, 'source> {
    checker: &'a Checker<'source>,
    requested: &'a BTreeMap<usize, Span>,
    active: BTreeSet<usize>,
    cached: BTreeMap<usize, Result<Vec<usize>, Span>>,
}

impl Deriver<'_, '_> {
    fn rule(&mut self, owner: SymbolId) -> Result<Vec<usize>, Span> {
        if let Some(rule) = self.cached.get(&owner.0) {
            return rule.clone();
        }
        let origin = self.checker.definitions[owner.0].span;
        if !self.requested.contains_key(&owner.0)
            || self.active.len() >= 64
            || !self.active.insert(owner.0)
        {
            return Err(origin);
        }
        let rule = self.fields(owner, origin);
        self.active.remove(&owner.0);
        self.cached.insert(owner.0, rule.clone());
        rule
    }

    fn fields(&mut self, owner: SymbolId, origin: Span) -> Result<Vec<usize>, Span> {
        let checker = self.checker;
        let mut required = BTreeSet::new();
        if let Some(record) = checker.records.get(&owner.0) {
            for (ty, field_span) in record.copy_fields().ok_or(origin)? {
                self.require(ty, owner, &mut required).ok_or(field_span)?;
            }
        } else if let Some(variants) = checker.enums.get(&owner.0).and_then(Option::as_ref) {
            for variant in variants {
                for ty in &variant.payload {
                    self.require(ty, owner, &mut required).ok_or(variant.span)?;
                }
            }
        } else {
            return Err(origin);
        }
        Ok(required.into_iter().collect())
    }

    fn require(
        &mut self,
        ty: &Ty,
        current: SymbolId,
        required: &mut BTreeSet<usize>,
    ) -> Option<()> {
        match ty {
            Ty::Parameter { owner, name } if *owner == current => {
                let param = self.checker.generic_names[&current.0]
                    .iter()
                    .position(|param| param == name)?;
                required.insert(param);
            }
            Ty::Named(owner, args) => {
                for index in self.rule(*owner).ok()? {
                    self.require(args.get(index)?, current, required)?;
                }
            }
            ty if structural(ty) => {
                for field in ty.children() {
                    self.require(field, current, required)?;
                }
            }
            ty if copy_leaf(ty) => {}
            _ => return None,
        }
        Some(())
    }
}

fn structural(ty: &Ty) -> bool {
    matches!(
        ty,
        Ty::Tuple(_) | Ty::Array(..) | Ty::Range(_) | Ty::Option(_) | Ty::Result(..)
    )
}

fn copy_leaf(ty: &Ty) -> bool {
    matches!(
        ty,
        Ty::Int
            | Ty::Float
            | Ty::Bool
            | Ty::Char
            | Ty::Str
            | Ty::Void
            | Ty::Never
            | Ty::Color
            | Ty::Length
            | Ty::Duration
            | Ty::Ref { mutable: false, .. }
    )
}
