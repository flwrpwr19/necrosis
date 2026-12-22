use necrosis_diags::Span;
use necrosis_syntax::{Expr, UnaryOp};

use super::{scalar, unsupported, Builder, LowerError};
use crate::{InstructionKind, Value};

impl Builder<'_> {
    pub(super) fn borrow_local(&mut self, operand: &Expr, span: Span) -> Result<Value, LowerError> {
        if let Expr::Unary(UnaryOp::Deref, reference) = operand {
            return self.mutable_reference_value(reference, span);
        }
        let Expr::Ident(name) = operand else {
            return Err(unsupported(
                span,
                "native mutable borrow requires a local or a reborrow",
            ));
        };
        let local = self.local(name, span)?;
        let ty = self.locals[local.0].mutable_reference().ok_or_else(|| {
            unsupported(
                span,
                "native mutable borrow requires a scalar, str, record, or collection local",
            )
        })?;
        let out = self.temp(ty);
        self.emit(span, InstructionKind::BorrowLocal { out, local });
        Ok(Value::Temp(out))
    }

    pub(super) fn dereference(&mut self, operand: &Expr, span: Span) -> Result<Value, LowerError> {
        let ty = scalar(&self.native_ty(operand, span)?, span)?;
        let reference = self.required(operand, span)?;
        let Some(tissue) = ty.referent() else {
            // Existing immutable borrows use the native representation of
            // the shared value. The source checker enforces the loan.
            return Ok(reference);
        };
        if tissue.owned_value().is_some() {
            return Err(unsupported(
                span,
                "an owner cannot be moved out of a mutable reference",
            ));
        }
        let out = self.temp(tissue);
        self.emit(span, InstructionKind::LoadRef { out, reference });
        Ok(Value::Temp(out))
    }

    pub(super) fn assign(
        &mut self,
        left: &Expr,
        right: &Expr,
        span: Span,
    ) -> Result<Option<Value>, LowerError> {
        let Some(value) = self.expression(right, span)? else {
            if self.current.is_none() {
                return Ok(None);
            }
            return Err(unsupported(span, "assignment requires a value"));
        };
        self.assign_value(left, value, span)?;
        Ok(Some(value))
    }

    pub(super) fn assign_value(
        &mut self,
        left: &Expr,
        value: Value,
        span: Span,
    ) -> Result<(), LowerError> {
        match left {
            Expr::Ident(name) => {
                let local = self.local(name, span)?;
                self.emit(span, InstructionKind::Store { local, value });
            }
            Expr::Unary(UnaryOp::Deref, reference) => {
                if let Some(tissue) = scalar(&self.native_ty(reference, span)?, span)?.owned_value()
                {
                    let replacement = self.allocate_owned(tissue, vec![value], span)?;
                    return self.assign_value(reference, replacement, span);
                }
                let reference = self.mutable_reference_value(reference, span)?;
                self.emit(span, InstructionKind::StoreRef { reference, value });
            }
            Expr::Field(base, field) => self.replace_record_field(base, field, value, span)?,
            Expr::Index(base, index) => {
                self.assign_index(base, index, value, span)?;
            }
            _ => {
                return Err(unsupported(
                    span,
                    "native assignment requires a local or mutable reference",
                ))
            }
        }
        Ok(())
    }

    fn mutable_reference_value(&mut self, expr: &Expr, span: Span) -> Result<Value, LowerError> {
        if scalar(&self.native_ty(expr, span)?, span)?
            .referent()
            .is_none()
        {
            return Err(unsupported(
                span,
                "operation requires a native mutable reference",
            ));
        }
        self.required(expr, span)
    }
}
