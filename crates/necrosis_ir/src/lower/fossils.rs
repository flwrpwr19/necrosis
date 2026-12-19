use necrosis_diags::Span;
use necrosis_syntax::{Expr, UnaryOp};

use super::{unsupported, Builder, LowerError};
use crate::Value;

impl Builder<'_> {
    pub(super) fn fossil(&mut self, fossil: &Expr, span: Span) -> Result<Value, LowerError> {
        match fossil {
            Expr::Int(value) => Ok(Value::Int(*value)),
            Expr::Float(value) => Ok(Value::Float(value.to_bits())),
            Expr::Char(value) => Ok(Value::Char(*value)),
            Expr::Bool(value) => Ok(Value::Bool(*value)),
            Expr::Str(value) => Ok(self.string(value, span)),
            Expr::Unary(UnaryOp::Neg, operand) => {
                if let Expr::Float(value) = operand.as_ref() {
                    return Ok(Value::Float((-value).to_bits()));
                }
                if let Expr::Int(value) = operand.as_ref() {
                    if let Some(value) = value.checked_neg() {
                        return Ok(Value::Int(value));
                    }
                }
                Err(unsupported(
                    span,
                    "native fossil requires a constant numeric negation",
                ))
            }
            _ => Err(unsupported(
                span,
                "native fossil requires an int, float, char, bool, or str literal",
            )),
        }
    }
}
