use necrosis_diags::Span;
use necrosis_infer::Ty;
use necrosis_syntax::Expr;

use super::{payload_tissue, unsupported, Builder, LowerError};
use crate::{BlockId, Callee, InstructionKind, Intrinsic, Scalar, Terminator, Value};

impl Builder<'_> {
    pub(super) fn string(&mut self, value: &str, span: Span) -> Value {
        let out = self.temp(Scalar::Str);
        self.emit(
            span,
            InstructionKind::String {
                out,
                value: value.into(),
            },
        );
        Value::Temp(out)
    }

    pub(super) fn result_intrinsic(
        &mut self,
        intrinsic: Intrinsic,
        args: Vec<Value>,
        ty: Scalar,
        span: Span,
    ) -> Value {
        self.emit_call(Callee::Intrinsic(intrinsic), args, Some(ty), span)
            .expect("call defines an output")
    }

    pub(super) fn str_concat(&mut self, left: Value, right: Value, span: Span) -> Value {
        self.result_intrinsic(Intrinsic::StrConcat, vec![left, right], Scalar::Str, span)
    }

    pub(super) fn wrap_variant(
        &mut self,
        intrinsic: Intrinsic,
        args: &[Expr],
        span: Span,
    ) -> Result<Option<Value>, LowerError> {
        let [argument] = args else {
            return Err(unsupported(span, "variant requires one payload"));
        };
        let Some(payload) = self.payload_value(argument, span)? else {
            return Ok(None);
        };
        let container = if intrinsic == Intrinsic::OptionSome {
            Scalar::Option
        } else {
            Scalar::Result
        };
        Ok(Some(self.result_intrinsic(
            intrinsic,
            vec![payload],
            container,
            span,
        )))
    }

    pub(super) fn payload_value(
        &mut self,
        argument: &Expr,
        span: Span,
    ) -> Result<Option<Value>, LowerError> {
        let ty = self.native_ty(argument, span)?;
        payload_tissue(&ty, span)?;
        let void = matches!(ty, Ty::Void);
        let value = self.expression(argument, span)?;
        if self.current.is_none() {
            return Ok(None);
        }
        if void {
            return Ok(Some(Value::Int(0)));
        }
        value
            .map(Some)
            .ok_or_else(|| unsupported(span, "variant payload has no native value"))
    }

    pub(super) fn propagate_variant(
        &mut self,
        expression: &Expr,
        operand: &Expr,
        span: Span,
    ) -> Result<Option<Value>, LowerError> {
        let test = match self.native_ty(operand, span)? {
            Ty::Result(..) => Intrinsic::ResultIsOk,
            Ty::Option(_) => Intrinsic::OptionIsSome,
            _ => {
                return Err(unsupported(
                    span,
                    "native propagation requires Result or Option",
                ))
            }
        };
        let result = self.required(operand, span)?;
        let (yes, no) = self.branch_variant(test, result, span);
        self.current = Some(no);
        self.finish(Terminator::Return(Some(result)));
        self.current = Some(yes);
        let ty = self.native_ty(expression, span)?;
        if matches!(ty, Ty::Void) {
            return Ok(None);
        }
        let kind = payload_tissue(&ty, span)?;
        let projection = if test == Intrinsic::OptionIsSome {
            Intrinsic::OptionPayload
        } else {
            Intrinsic::ResultPayload
        };
        Ok(Some(self.result_intrinsic(
            projection,
            vec![result],
            kind,
            span,
        )))
    }

    pub(super) fn branch_variant(
        &mut self,
        test: Intrinsic,
        value: Value,
        span: Span,
    ) -> (BlockId, BlockId) {
        let condition = self.result_intrinsic(test, vec![value], Scalar::Bool, span);
        let yes = self.block();
        let no = self.block();
        self.finish(Terminator::Branch { condition, yes, no });
        (yes, no)
    }
}
