use necrosis_diags::{Lesion, Severity, Span};
use necrosis_match::{Constructor, Coverage, Pattern as MatrixPattern, Usefulness};
use necrosis_resolve::Target;
use necrosis_syntax::{Expr, MatchExpr, Pattern, UnaryOp};

use crate::source::{site, specialize, Checker};
use crate::Ty;

#[derive(Clone, PartialEq, Eq)]
enum Tag {
    Literal(String),
    Tuple,
    Variant(String),
    Record(String, Vec<String>),
}

type TypedPattern = MatrixPattern<Tag, Ty>;

impl Checker<'_> {
    pub(super) fn check_match_coverage(
        &mut self,
        node: &MatchExpr,
        span: Span,
        scrutinee: &Ty,
    ) -> Option<Vec<bool>> {
        let mut matrix = Coverage::new();
        let mut reachable = Vec::new();
        for arm in &node.arms {
            let Some(pattern) = self.matrix_pattern(&arm.pattern, scrutinee, arm.span) else {
                return self.defer(span);
            };
            match matrix.test(
                scrutinee.clone(),
                pattern.clone(),
                |ty| self.domain(ty),
                fresh_literal,
            ) {
                Usefulness::Covered => reachable.push(false),
                Usefulness::Uncovered(_) => {
                    reachable.push(true);
                    matrix.add(pattern);
                }
                Usefulness::Inconclusive => return self.defer(span),
            }
        }
        for (arm, reaches) in node.arms.iter().zip(&reachable) {
            if !reaches {
                self.unreachable_match_arms.insert(site(arm.span));
                self.lesions.push(Lesion {
                    severity: Severity::Warning,
                    code: "W402".into(),
                    span: arm.span,
                    message: "match arm is unreachable".into(),
                    cause: Some("preceding arms already cover this pattern".into()),
                    reckoning: Vec::new(),
                    prognosis: Some("remove the redundant arm".into()),
                });
            }
        }
        match matrix.test(
            scrutinee.clone(),
            TypedPattern::Wild(scrutinee.clone()),
            |ty| self.domain(ty),
            fresh_literal,
        ) {
            Usefulness::Covered => {}
            Usefulness::Uncovered(witness) => {
                self.lesions.push(Lesion {
                    severity: Severity::Error,
                    code: "E401".into(),
                    span,
                    message: format!(
                        "match not exhaustive: missing `{}`",
                        self.render_witness(&witness, false),
                    ),
                    cause: None,
                    reckoning: Vec::new(),
                    prognosis: Some("add a match arm for the missing pattern".into()),
                });
                return None;
            }
            Usefulness::Inconclusive => return self.defer(span),
        }
        Some(reachable)
    }

    fn domain(&self, ty: &Ty) -> Option<Vec<Constructor<Tag, Ty>>> {
        let variant = |name: &str, fields| (Tag::Variant(name.into()), fields);
        match self.solver.normalize(ty) {
            Ty::Bool => Some(vec![
                (Tag::Literal("false".into()), Vec::new()),
                (Tag::Literal("true".into()), Vec::new()),
            ]),
            Ty::Void => Some(vec![(Tag::Tuple, Vec::new())]),
            Ty::Tuple(fields) => Some(vec![(Tag::Tuple, fields)]),
            Ty::Option(inner) => Some(vec![variant("Some", vec![*inner]), variant("None", vec![])]),
            Ty::Result(ok, error) => {
                Some(vec![variant("Ok", vec![*ok]), variant("Err", vec![*error])])
            }
            Ty::Named(id, args) => {
                let name = &self.definitions[id.0].name;
                let parameters = self.generic_names.get(&id.0)?;
                if let Some(variants) = self.enums.get(&id.0).and_then(Option::as_ref) {
                    let args = parameters.iter().map(String::as_str).zip(args).collect();
                    return Some(
                        variants
                            .iter()
                            .map(|entry| {
                                let fields = entry
                                    .payload
                                    .iter()
                                    .map(|ty| specialize(ty, id, &args))
                                    .collect();
                                (Tag::Variant(format!("{name}::{}", entry.name)), fields)
                            })
                            .collect(),
                    );
                }
                let fields = self.records.get(&id.0)?.ordered(id, parameters, &args)?;
                let (names, args) = fields.into_iter().unzip();
                Some(vec![(Tag::Record(name.clone(), names), args)])
            }
            Ty::Never => Some(Vec::new()),
            _ => None,
        }
    }

    fn matrix_pattern(&self, pattern: &Pattern, ty: &Ty, span: Span) -> Option<TypedPattern> {
        let target = self.pattern_variant(pattern, span);
        let (constructor, children) = match pattern {
            Pattern::Wildcard | Pattern::Binding(_) => return Some(TypedPattern::Wild(ty.clone())),
            Pattern::Ident(_) if target.is_none() => return Some(TypedPattern::Wild(ty.clone())),
            Pattern::Literal(value) => {
                return Some(TypedPattern::Constructor(
                    Tag::Literal(literal(value)?),
                    Vec::new(),
                ));
            }
            Pattern::Tuple(parts) => (0, parts.as_slice()),
            Pattern::Variant(_, parts) => (variant_index(target?)?, parts.as_slice()),
            Pattern::Ident(_) => (variant_index(target?)?, &[][..]),
            Pattern::Struct(_, fields) => {
                let (tag, types) = self.domain(ty)?.into_iter().next()?;
                let Tag::Record(_, names) = &tag else {
                    return None;
                };
                let parts = names
                    .iter()
                    .zip(&types)
                    .map(|(name, member)| {
                        if let Some((_, pattern)) = fields.iter().find(|(field, _)| field == name) {
                            self.matrix_pattern(pattern, member, span)
                        } else {
                            Some(TypedPattern::Wild(member.clone()))
                        }
                    })
                    .collect::<Option<_>>()?;
                return Some(TypedPattern::Constructor(tag, parts));
            }
        };
        let (tag, types) = self.domain(ty)?.into_iter().nth(constructor)?;
        let parts = children
            .iter()
            .zip(&types)
            .map(|(pattern, member)| self.matrix_pattern(pattern, member, span))
            .collect::<Option<_>>()?;
        Some(TypedPattern::Constructor(tag, parts))
    }

    fn render_witness(&self, witness: &TypedPattern, typed: bool) -> String {
        match witness {
            TypedPattern::Wild(ty) if typed => {
                let ty = self.solver.normalize(ty);
                match ty {
                    Ty::Var(_) => "_".into(),
                    Ty::Named(id, _) => self.definitions[id.0].name.clone(),
                    _ => ty.to_string(),
                }
            }
            TypedPattern::Wild(_) => "_".into(),
            TypedPattern::Constructor(tag, children) => {
                let render_parts = |typed| {
                    children
                        .iter()
                        .map(|part| self.render_witness(part, typed))
                        .collect::<Vec<_>>()
                        .join(", ")
                };
                match tag {
                    Tag::Literal(literal) => literal.clone(),
                    Tag::Tuple => format!(
                        "({}{})",
                        render_parts(false),
                        if children.len() == 1 { "," } else { "" }
                    ),
                    Tag::Variant(name) if children.is_empty() => name.clone(),
                    Tag::Variant(name) => format!("{name}({})", render_parts(true)),
                    Tag::Record(name, fields) => {
                        let fields = fields
                            .iter()
                            .zip(children)
                            .map(|(field, part)| {
                                format!("{field}: {}", self.render_witness(part, false))
                            })
                            .collect::<Vec<_>>()
                            .join(", ");
                        format!("{name} {{ {fields} }}")
                    }
                }
            }
        }
    }
}

fn variant_index(target: Target) -> Option<usize> {
    match target {
        Target::Builtin("Some" | "Ok") => Some(0),
        Target::Builtin("None" | "Err") => Some(1),
        Target::Variant { ordinal, .. } => Some(ordinal),
        _ => None,
    }
}

fn literal(value: &Expr) -> Option<String> {
    Some(match value {
        Expr::Bool(value) => value.to_string(),
        Expr::Int(value) => value.to_string(),
        Expr::Float(value) if *value == 0.0 => "0.0".into(),
        Expr::Float(value) => format!("{value:?}"),
        Expr::Char(value) => format!("{value:?}"),
        Expr::Str(value) => format!("{value:?}"),
        Expr::Color(value) => format!("#{value:08x}"),
        Expr::Unary(UnaryOp::Neg, value) => match value.as_ref() {
            Expr::Int(value) => value.checked_neg()?.to_string(),
            Expr::Float(value) if *value == 0.0 => "0.0".into(),
            Expr::Float(value) => format!("{:?}", -value),
            _ => return None,
        },
        _ => return None,
    })
}

fn fresh_literal(ty: &Ty, occupied: &[&Tag]) -> Option<Tag> {
    let capacity = occupied.len().saturating_add(1);
    let new = |literal| {
        let tag = Tag::Literal(literal);
        (!occupied.contains(&&tag)).then_some(tag)
    };
    match ty {
        Ty::Int => (0..capacity).find_map(|value| new(value.to_string())),
        Ty::Float => (0..capacity).find_map(|value| new(format!("{value}.0"))),
        Ty::Str => std::iter::once("\"\"".to_owned())
            .chain((0..capacity).map(|value| format!("\"{value}\"")))
            .find_map(new),
        Ty::Char => ('a'..='z')
            .chain('\0'..'a')
            .chain('{'..=char::MAX)
            .take(capacity)
            .find_map(|value| new(format!("{value:?}"))),
        Ty::Color => (0..capacity).find_map(|value| new(format!("#{value:08x}"))),
        _ => None,
    }
}
