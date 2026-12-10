//! Static evaluation of checked match expressions.

use necrosis_diags::Span;
use necrosis_resolve::Target;
use necrosis_syntax::{MatchExpr, Pattern};

use crate::value::{evaluate, Environment, Value};
use crate::{Program, WebError};

pub(super) fn is_variant(target: Target) -> bool {
    matches!(
        target,
        Target::Variant { .. } | Target::Builtin("Some" | "None" | "Ok" | "Err")
    )
}

pub(super) fn evaluate_match(
    program: &Program<'_>,
    node: &MatchExpr,
    scope: &Environment,
    span: Span,
) -> Result<Value, WebError> {
    let value = evaluate(program, &node.scrutinee, scope, span)?;
    for arm in &node.arms {
        let mut local = scope.clone();
        if matches(program, &arm.pattern, &value, &mut local, arm.span)? {
            return evaluate(program, &arm.body, &local, arm.span);
        }
    }
    Err(WebError::at(span, "static match reached no matching arm"))
}

fn matches(
    program: &Program<'_>,
    pattern: &Pattern,
    value: &Value,
    scope: &mut Environment,
    span: Span,
) -> Result<bool, WebError> {
    Ok(match pattern {
        Pattern::Wildcard => true,
        Pattern::Ident(name) | Pattern::Binding(name) => {
            let target = program.target(std::slice::from_ref(name), span);
            if let Some(variant) =
                target.filter(|target| matches!(pattern, Pattern::Ident(_)) && is_variant(*target))
            {
                return Ok(matches!(value, Value::Variant(found, fields)
                    if *found == variant && fields.is_empty()));
            }
            scope.locals.insert(name.clone(), value.clone());
            true
        }
        Pattern::Literal(literal) => {
            let literal = evaluate(program, literal, scope, span)?;
            literal == value.clone().concrete(span)?
        }
        Pattern::Tuple(patterns) => match value {
            Value::Tuple(fields) => return fields_match(program, patterns, fields, scope, span),
            _ => false,
        },
        Pattern::Variant(path, patterns) => match value {
            Value::Variant(variant, fields) if Some(*variant) == program.target(path, span) => {
                return fields_match(program, patterns, fields, scope, span);
            }
            _ => false,
        },
        Pattern::Struct(_, patterns) => {
            let Value::Record(fields) = value else {
                return Ok(false);
            };
            for (field, pattern) in patterns {
                let Some(value) = fields.get(field) else {
                    return Ok(false);
                };
                if !matches(program, pattern, value, scope, span)? {
                    return Ok(false);
                }
            }
            true
        }
    })
}

fn fields_match(
    program: &Program<'_>,
    patterns: &[Pattern],
    fields: &[Value],
    scope: &mut Environment,
    span: Span,
) -> Result<bool, WebError> {
    if patterns.len() != fields.len() {
        return Ok(false);
    }
    for (pattern, field) in patterns.iter().zip(fields) {
        if !matches(program, pattern, field, scope, span)? {
            return Ok(false);
        }
    }
    Ok(true)
}
