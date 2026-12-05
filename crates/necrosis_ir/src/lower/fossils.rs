use necrosis_diags::Span;
use necrosis_syntax::{Expr, UnaryOp};

use super::{unsupported, Builder, LowerError};
use crate::Value;

impl Builder<'_> {
    pub(super) fn fossil(&mut self, fossil: &Expr, span: Span) -> Result<Value, LowerError> {
        match fossil {
            Expr::Int(value) => Ok(Value::Int(*value)),
            Expr::Bool(value) => Ok(Value::Bool(*value)),
            Expr::Str(value) => Ok(self.string(value, span)),
            Expr::Unary(UnaryOp::Neg, operand) => {
                if let Expr::Int(value) = operand.as_ref() {
                    if let Some(value) = value.checked_neg() {
                        return Ok(Value::Int(value));
                    }
                }
                Err(unsupported(
                    span,
                    "native fossil requires a constant int negation",
                ))
            }
            _ => Err(unsupported(
                span,
                "native fossil requires an int, bool, or str literal",
            )),
        }
    }
}
