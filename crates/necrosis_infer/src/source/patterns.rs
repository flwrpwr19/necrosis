use std::collections::BTreeMap;

use necrosis_diags::Span;
use necrosis_resolve::Target;
use necrosis_syntax::{Expr, MatchExpr, Pattern};

use super::Checker;
use crate::{BindingMode, Ty};

impl Checker<'_> {
    pub(super) fn match_value(
        &mut self,
        node: &MatchExpr,
        span: Span,
        ret: Option<&Ty>,
        used: bool,
    ) -> Option<Ty> {
        let scrutinee = self.expr(&node.scrutinee, span, ret);
        let mut output = Ty::Never;
        let mut valid = scrutinee.is_some();
        for arm in &node.arms {
            self.locals.push(BTreeMap::new());
            valid &= self.pattern(&arm.pattern, scrutinee.as_ref(), arm.span);
            let value = self.expr(&arm.body, arm.span, ret);
            self.locals.pop();
            match value {
                Some(Ty::Never) => {}
                Some(ty) if output == Ty::Never => output = ty,
                Some(ty) if used && valid => {
                    valid &= self.check_pair(Some(&output), Some(&ty), arm.span, None);
                }
                Some(_) => {}
                None => valid = false,
            }
        }

        let scrutinee = self.solver.normalize(&scrutinee?);
        if !valid {
            return None;
        }
        if !covers_match(node, &scrutinee) {
            return self.defer(span);
        }
        if !used && output != Ty::Never {
            Some(Ty::Void)
        } else {
            Some(output)
        }
    }

    fn pattern(&mut self, pattern: &Pattern, expected: Option<&Ty>, span: Span) -> bool {
        match pattern {
            Pattern::Wildcard => expected.is_some(),
            Pattern::Ident(name) if name == "None" => {
                if self.target(std::slice::from_ref(name), span) == Some(Target::Builtin("None")) {
                    let ty = self.variant_value(name);
                    self.check_pair(expected, Some(&ty), span, None)
                } else {
                    self.deferred.push(span);
                    false
                }
            }
            Pattern::Ident(name) => {
                self.bind(name, expected, span, BindingMode::Monomorphic, false);
                expected.is_some()
            }
            Pattern::Literal(value) => {
                let ty = self.expr(value, span, None);
                self.check_pair(expected, ty.as_ref(), span, None)
            }
            Pattern::Tuple(items) => {
                let members: Vec<_> = items.iter().map(|_| self.solver.fresh()).collect();
                let shape = Ty::Tuple(members.clone());
                let matches = self.check_pair(expected, Some(&shape), span, None);
                let mut valid = matches;
                for (child, ty) in items.iter().zip(&members) {
                    valid &= self.pattern(child, matches.then_some(ty), span);
                }
                valid
            }
            Pattern::Variant(name, children) => {
                self.variant_pattern(name, children, expected, span)
            }
        }
    }

    fn variant_pattern(
        &mut self,
        name: &String,
        children: &[Pattern],
        expected: Option<&Ty>,
        span: Span,
    ) -> bool {
        let target = self.target(std::slice::from_ref(name), span);
        let supported = matches!(target, Some(Target::Builtin("Some" | "Ok" | "Err")));
        if !supported {
            if target == Some(Target::Builtin("None")) {
                self.type_error(span, "`None` has no payload pattern".into(), None);
            } else {
                self.deferred.push(span);
            }
        } else if children.len() != 1 {
            self.type_error(span, format!("`{name}` expects one payload pattern"), None);
        } else if let Ty::Function(params, output) = self.variant_value(name) {
            let matches = self.check_pair(expected, Some(&output), span, None);
            return self.pattern(&children[0], matches.then_some(&params[0]), span) && matches;
        }

        for child in children {
            self.pattern(child, None, span);
        }
        false
    }

    pub(super) fn variant_value(&mut self, name: &str) -> Ty {
        let first = self.solver.fresh();
        match name {
            "None" => Ty::Option(Box::new(first)),
            "Some" => Ty::Function(vec![first.clone()], Box::new(Ty::Option(Box::new(first)))),
            "Ok" => {
                let error = self.solver.fresh();
                Ty::Function(
                    vec![first.clone()],
                    Box::new(Ty::Result(Box::new(first), Box::new(error))),
                )
            }
            "Err" => {
                let ok = self.solver.fresh();
                Ty::Function(
                    vec![first.clone()],
                    Box::new(Ty::Result(Box::new(ok), Box::new(first))),
                )
            }
            _ => unreachable!("checked builtin variant"),
        }
    }

    pub(super) fn propagate(&mut self, node: &Expr, span: Span, ret: Option<&Ty>) -> Option<Ty> {
        let ty = self.expr(node, span, ret)?;
        let (value, propagated) = match self.solver.normalize(&ty) {
            Ty::Option(value) => (value, Ty::Option(Box::new(self.solver.fresh()))),
            Ty::Result(value, error) => (value, Ty::Result(Box::new(self.solver.fresh()), error)),
            Ty::Var(_) => return self.defer(span),
            other => {
                self.type_error(
                    span,
                    format!("`?` requires an Option or Result, found `{other}`"),
                    None,
                );
                return None;
            }
        };
        let Some(ret) = ret else {
            self.type_error(
                span,
                "`?` requires an enclosing rite or closure".into(),
                None,
            );
            return None;
        };
        self.check_pair(Some(ret), Some(&propagated), span, None)
            .then_some(*value)
    }
}

fn covers_match(node: &MatchExpr, scrutinee: &Ty) -> bool {
    if node.arms.iter().any(|arm| irrefutable(&arm.pattern)) {
        return true;
    }
    let covers_variant = |expected: &str| {
        node.arms.iter().any(|arm| match &arm.pattern {
            Pattern::Variant(name, payload) => name == expected && payload.iter().all(irrefutable),
            Pattern::Ident(name) => name == expected,
            _ => false,
        })
    };
    match scrutinee {
        Ty::Option(_) => covers_variant("Some") && covers_variant("None"),
        Ty::Result(..) => covers_variant("Ok") && covers_variant("Err"),
        Ty::Bool => [true, false].into_iter().all(|value| {
            node.arms.iter().any(|arm| matches!(&arm.pattern, Pattern::Literal(Expr::Bool(found)) if *found == value))
        }),
        _ => false,
    }
}

fn irrefutable(pattern: &Pattern) -> bool {
    match pattern {
        Pattern::Wildcard => true,
        Pattern::Ident(name) => name != "None",
        Pattern::Tuple(items) => items.iter().all(irrefutable),
        Pattern::Literal(_) | Pattern::Variant(..) => false,
    }
}
