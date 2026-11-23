use std::collections::BTreeMap;

use necrosis_diags::Span;
use necrosis_resolve::SymbolId;
use necrosis_syntax::{TomeItem, Type};

use super::{specialize, Checker};
use crate::{BindingMode, Scheme, Ty};

#[derive(Clone)]
pub(super) struct Alias {
    ty: Type,
    span: Span,
    has_bounds: bool,
}

impl Checker<'_> {
    pub(super) fn register_alias(&mut self, item: &TomeItem, outer: Span) {
        match item {
            TomeItem::Expose(inner) => self.register_alias(&inner.node, outer),
            TomeItem::TypeAlias(decl) => {
                if let Some(id) = self.declaration(&decl.name, outer) {
                    self.generic_names.insert(
                        id.0,
                        decl.generics
                            .iter()
                            .map(|param| param.name.clone())
                            .collect(),
                    );
                    self.aliases.insert(
                        id.0,
                        Alias {
                            ty: decl.ty.clone(),
                            span: decl.span,
                            has_bounds: decl.generics.iter().any(|param| param.bound.is_some()),
                        },
                    );
                }
            }
            _ => {}
        }
    }

    pub(super) fn alias_scheme(&mut self, owner: SymbolId, span: Span) -> Option<Scheme> {
        if let Some(scheme) = self.alias_schemes.get(&owner.0) {
            return scheme.clone();
        }
        let alias = self.aliases.get(&owner.0)?.clone();
        let name = &self.definitions[owner.0].name;
        if self.active_aliases.len() >= 64 {
            self.type_error(
                span,
                format!("tissue alias `{name}` exceeds the expansion depth limit"),
                Some(alias.span),
            );
            return None;
        }
        if !self.active_aliases.insert(owner.0) {
            self.type_error(
                span,
                format!("recursive tissue alias `{name}`"),
                Some(alias.span),
            );
            return None;
        }
        let previous = self.active_generic_owner.replace(owner);
        let ty = if alias.has_bounds {
            self.defer(alias.span)
        } else {
            self.annotation(&alias.ty, alias.span)
        };
        self.active_generic_owner = previous;
        self.active_aliases.remove(&owner.0);
        let scheme = ty.and_then(|ty| {
            if alias_fits(owner, &ty, &BTreeMap::new()) {
                Some(self.solver.generalize(&ty, &[], BindingMode::Generalizable))
            } else {
                self.oversized_alias(owner, alias.span);
                None
            }
        });
        self.alias_schemes.insert(owner.0, scheme.clone());
        scheme
    }

    pub(super) fn expand_alias(
        &mut self,
        owner: SymbolId,
        args: &[Type],
        span: Span,
    ) -> Option<Ty> {
        let arity = self.generic_names[&owner.0].len();
        if arity != args.len() {
            let decl = &self.definitions[owner.0];
            self.type_error(
                span,
                format!(
                    "`{}` expects {arity} type argument(s), found {}",
                    decl.name,
                    args.len()
                ),
                Some(decl.span),
            );
            return None;
        }
        let scheme = self.alias_scheme(owner, span)?;
        let resolved = args
            .iter()
            .map(|arg| self.annotation(arg, span))
            .collect::<Option<Vec<_>>>()?;
        let replacements = self.generic_names[&owner.0]
            .iter()
            .map(String::as_str)
            .zip(resolved)
            .collect();
        if !alias_fits(owner, scheme.body(), &replacements) {
            self.oversized_alias(owner, span);
            return None;
        }
        Some(specialize(
            &self.solver.instantiate(&scheme),
            owner,
            &replacements,
        ))
    }

    fn oversized_alias(&mut self, owner: SymbolId, span: Span) {
        let decl = &self.definitions[owner.0];
        self.type_error(
            span,
            format!("tissue alias `{}` expands to an oversized type", decl.name),
            Some(decl.span),
        );
    }
}

fn alias_fits(owner: SymbolId, ty: &Ty, replacements: &BTreeMap<&str, Ty>) -> bool {
    let mut pending = vec![(ty, 0, true)];
    let mut count = 0;
    while let Some((ty, depth, replace)) = pending.pop() {
        let (ty, replace) = match ty {
            Ty::Parameter {
                owner: declaring,
                name,
            } if replace && *declaring == owner => replacements
                .get(name.as_str())
                .map_or((ty, replace), |value| (value, false)),
            _ => (ty, replace),
        };
        count += 1;
        if count > 4096 || depth > 96 {
            return false;
        }
        pending.extend(ty.children().map(|child| (child, depth + 1, replace)));
    }
    true
}
