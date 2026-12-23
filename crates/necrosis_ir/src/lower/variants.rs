use std::collections::BTreeMap;

use necrosis_diags::Span;
use necrosis_infer::Ty;
use necrosis_resolve::Target;
use necrosis_syntax::{MatchExpr, Pattern};

use super::{payload_tissue, unsupported, Builder, LowerError};
use crate::{Binary, BlockId, Intrinsic, Scalar, Terminator, Value};

impl Builder<'_> {
    pub(super) fn match_value(
        &mut self,
        node: &MatchExpr,
        result: Option<Scalar>,
        span: Span,
    ) -> Result<Option<Value>, LowerError> {
        let ty = self.native_ty(&node.scrutinee, span)?;
        match ty {
            Ty::Int | Ty::Bool => return self.match_scalar(node, result, span),
            Ty::Named(..) if !self.context.inferred.is_enum(&ty) => {
                self.record_fields(&ty, span)?;
            }
            Ty::Named(..)
            | Ty::Option(_)
            | Ty::Result(..)
            | Ty::Tuple(_)
            | Ty::Void
            | Ty::Float
            | Ty::Char
            | Ty::Str => {}
            _ => {
                return Err(unsupported(
                    span,
                    "scrutinee tissue is outside native match",
                ))
            }
        }
        let input = self.required(&node.scrutinee, span)?;
        let output = result.map(|ty| self.slot(ty));
        let mut exits = Vec::new();
        for arm in &node.arms {
            self.scopes.push(BTreeMap::new());
            self.owned_scopes.push(Vec::new());
            let mut next = None;
            self.payload_pattern(&arm.pattern, &ty, input, &mut next, arm.span)?;
            let value = self.expression(&arm.body, arm.span)?;
            self.scopes.pop();
            self.exit_owner_scope(value, arm.span);
            if let Some(exit) = self.branch_exit(output, value, arm.span)? {
                exits.push(exit);
            }
            self.current = next;
            if next.is_none() {
                break;
            }
        }
        if self.current.is_some() {
            // The source checker proved exhaustiveness. This edge remains in
            // MIR because the backend sees opaque payload tags.
            let message = self.string("native match received an invalid value", span);
            self.finish(Terminator::Panic(message));
        }
        Ok(self.match_join(output, exits, span))
    }

    pub(super) fn payload_pattern(
        &mut self,
        pattern: &Pattern,
        ty: &Ty,
        input: Value,
        otherwise: &mut Option<BlockId>,
        span: Span,
    ) -> Result<(), LowerError> {
        match pattern {
            Pattern::Wildcard => Ok(()),
            Pattern::Ident(name) => match self.context.target(std::slice::from_ref(name), span) {
                Some(Target::Variant { tissue, ordinal }) => {
                    self.enum_pattern((tissue, ordinal), &[], ty, input, otherwise, span)
                }
                Some(Target::Builtin("None")) if matches!(ty, Ty::Option(_)) => {
                    self.variant_pattern("None", None, ty, input, otherwise, span)
                }
                _ => self.bind_pattern(name, input, span),
            },
            Pattern::Binding(name) => self.bind_pattern(name, input, span),
            Pattern::Literal(expr) => {
                let expected = self.pattern_literal(expr, span)?;
                let condition = self.binary(Binary::Eq, Scalar::Bool, input, expected, span);
                self.require_pattern(condition, true, otherwise);
                Ok(())
            }
            Pattern::Variant(path, fields) => {
                let name = match self.context.target(path, span) {
                    Some(Target::Variant { tissue, ordinal }) => {
                        return self.enum_pattern(
                            (tissue, ordinal),
                            fields,
                            ty,
                            input,
                            otherwise,
                            span,
                        );
                    }
                    Some(Target::Builtin(name)) => name,
                    _ => return Err(unsupported(span, "variant is outside native MIR")),
                };
                let pattern = match fields.as_slice() {
                    [] => None,
                    [pattern] => Some(pattern),
                    _ => return Err(unsupported(span, "native variant has at most one payload")),
                };
                self.variant_pattern(name, pattern, ty, input, otherwise, span)
            }
            Pattern::Struct(_, fields) => {
                let layout = self.record_fields(ty, span)?;
                self.record_pattern(&layout, input, fields, span, otherwise)
            }
            Pattern::Tuple(fields) => self.tuple_pattern(fields, ty, input, otherwise, span),
        }
    }

    fn variant_pattern(
        &mut self,
        name: &str,
        pattern: Option<&Pattern>,
        ty: &Ty,
        input: Value,
        otherwise: &mut Option<BlockId>,
        span: Span,
    ) -> Result<(), LowerError> {
        let (test, matches_when_true, projection) = match (ty, name) {
            (Ty::Option(item), "Some") => (
                Intrinsic::OptionIsSome,
                true,
                Some((Intrinsic::OptionPayload, item.as_ref())),
            ),
            (Ty::Option(_), "None") => (Intrinsic::OptionIsSome, false, None),
            (Ty::Result(ok, _), "Ok") => (
                Intrinsic::ResultIsOk,
                true,
                Some((Intrinsic::ResultPayload, ok.as_ref())),
            ),
            (Ty::Result(_, err), "Err") if matches!(err.as_ref(), Ty::Str | Ty::Var(_)) => (
                Intrinsic::ResultIsOk,
                false,
                Some((Intrinsic::ResultError, err.as_ref())),
            ),
            _ => return Err(unsupported(span, "variant is outside native MIR")),
        };
        let condition = self.result_intrinsic(test, vec![input], Scalar::Bool, span);
        self.require_pattern(condition, matches_when_true, otherwise);
        if let Some(pattern) = pattern {
            if matches!(pattern, Pattern::Wildcard)
                || matches!(pattern, Pattern::Tuple(fields) if fields.is_empty())
            {
                return Ok(());
            }
            let (projection, payload) =
                projection.ok_or_else(|| unsupported(span, "native variant has no payload"))?;
            let field = if projection == Intrinsic::ResultError {
                Scalar::Str
            } else {
                payload_tissue(payload, span)?
            };
            let value = self.result_intrinsic(projection, vec![input], field, span);
            self.payload_pattern(pattern, payload, value, otherwise, span)?;
        }
        Ok(())
    }
}
