mod usefulness;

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
        let mut valid_patterns = scrutinee.is_some();
        let mut outputs = Vec::new();
        for arm in &node.arms {
            self.locals.push(BTreeMap::new());
            valid_patterns &= self.pattern(&arm.pattern, scrutinee.as_ref(), arm.span);
            outputs.push(self.expr(&arm.body, arm.span, ret));
            self.locals.pop();
        }

        let scrutinee = self.solver.normalize(&scrutinee?);
        if !valid_patterns {
            return None;
        }
        let reachable = self.check_match_coverage(node, span, &scrutinee)?;
        let mut output = Ty::Never;
        let mut valid = true;
        for ((arm, value), reaches) in node.arms.iter().zip(outputs).zip(reachable) {
            if !reaches {
                continue;
            }
            let Some(ty) = value else {
                valid = false;
                continue;
            };
            let ty = self.solver.normalize(&ty);
            if ty == Ty::Never {
                continue;
            }
            if output == Ty::Never {
                output = ty;
            } else if used && valid {
                valid &= self.check_pair(Some(&output), Some(&ty), arm.span, None);
            }
        }
        if !valid {
            return None;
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
            Pattern::Ident(name) | Pattern::Binding(name) => {
                let path = std::slice::from_ref(name);
                if matches!(pattern, Pattern::Ident(_))
                    && matches!(
                        self.target(path, span),
                        Some(Target::Variant { .. } | Target::Builtin("None"))
                    )
                {
                    self.variant_pattern(path, &[], expected, span)
                } else {
                    if self
                        .locals
                        .last()
                        .is_some_and(|frame| frame.contains_key(name))
                    {
                        self.type_error(span, format!("duplicate pattern binding `{name}`"), None);
                        return false;
                    }
                    self.bind(name, expected, span, BindingMode::Monomorphic, false);
                    expected.is_some()
                }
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
            Pattern::Struct(path, fields) => self.struct_pattern(path, fields, expected, span),
            Pattern::Variant(name, children) => {
                self.variant_pattern(name, children, expected, span)
            }
        }
    }

    fn struct_pattern(
        &mut self,
        path: &[String],
        fields: &[(String, Pattern)],
        expected: Option<&Ty>,
        span: Span,
    ) -> bool {
        let Some(Target::Symbol(id)) = self.target(path, span) else {
            return false;
        };
        let Some(shape) = self.records.get(&id.0) else {
            self.type_error(
                span,
                format!("`{}` is not a record tissue", path.join("::")),
                None,
            );
            return false;
        };
        let params = &self.generic_names[&id.0];
        let args: Vec<_> = params.iter().map(|_| self.solver.fresh()).collect();
        let Some(layout) = shape.ordered(id, params, &args) else {
            self.defer::<()>(span);
            return false;
        };
        let shape = Ty::Named(id, args);
        let matches = self.check_pair(expected, Some(&shape), span, None);
        let mut valid = matches;
        let mut names = std::collections::BTreeSet::new();
        for (name, pattern) in fields {
            if !names.insert(name) {
                self.type_error(span, format!("duplicate pattern field `{name}`"), None);
                valid = false;
                continue;
            }
            let binding_type = layout
                .iter()
                .find(|(field, _)| field == name)
                .map(|(_, ty)| ty);
            if binding_type.is_none() {
                self.type_lesion(
                    "E206",
                    span,
                    format!("unknown pattern field `{name}`"),
                    None,
                );
            }
            valid &= self.pattern(pattern, binding_type.filter(|_| matches), span);
        }
        valid
    }

    fn variant_pattern(
        &mut self,
        path: &[String],
        children: &[Pattern],
        expected: Option<&Ty>,
        span: Span,
    ) -> bool {
        let variant = match self.target(path, span) {
            Some(Target::Builtin(name @ ("Some" | "None" | "Ok" | "Err"))) => {
                Some(self.variant_value(name))
            }
            Some(Target::Variant { tissue, ordinal }) => {
                self.enum_variant(tissue, ordinal, span).map(|(ty, _)| ty)
            }
            _ => self.defer(span),
        };
        if let Some(variant) = variant {
            let (params, output) = match variant {
                Ty::Function(params, output) => (params, *output),
                ty => (Vec::new(), ty),
            };
            if params.len() == children.len() {
                let matches = self.check_pair(expected, Some(&output), span, None);
                let mut valid = matches;
                for (child, ty) in children.iter().zip(&params) {
                    valid &= self.pattern(child, matches.then_some(ty), span);
                }
                return valid;
            }
            let name = path.join("::");
            let message = match params.len() {
                0 => format!("`{name}` has no payload pattern"),
                1 => format!("`{name}` expects one payload pattern"),
                count => format!("`{name}` expects {count} payload patterns"),
            };
            self.type_error(span, message, None);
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

impl Checker<'_> {
    fn pattern_variant(&self, pattern: &Pattern, span: Span) -> Option<Target> {
        match pattern {
            Pattern::Ident(name) => {
                self.target(std::slice::from_ref(name), span)
                    .filter(|target| {
                        matches!(target, Target::Variant { .. } | Target::Builtin("None"))
                    })
            }
            Pattern::Variant(path, _) => self.target(path, span),
            _ => None,
        }
    }
}
