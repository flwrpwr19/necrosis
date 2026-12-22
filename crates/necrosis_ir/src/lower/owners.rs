use necrosis_diags::Span;
use necrosis_resolve::Target;
use necrosis_syntax::{Expr, UnaryOp};

use super::{scalar, unsupported, Builder, LowerError};
use crate::{
    Callee, InstructionKind, Intrinsic, LocalId, OwnerSlot, Scalar, Value, VectorOperation,
};

impl Builder<'_> {
    pub(super) fn track_owner(&mut self, ty: Scalar, place: OwnerSlot) {
        let counted_local = ty.is_counted() && matches!(place, OwnerSlot::Local(_));
        if ty.owned_value().is_some() || counted_local {
            self.owned_scopes
                .last_mut()
                .expect("owner scope")
                .push(place);
        }
    }

    pub(super) fn exit_owner_scope(&mut self, value: Option<Value>, span: Span) {
        let places = self.owned_scopes.pop().expect("owner scope");
        if self.current.is_none() {
            return;
        }
        // Returning from the rite releases whatever its outermost scope holds.
        let returning = self.owned_scopes.len() == 1;
        for place in places.into_iter().rev() {
            if matches!(value, Some(Value::Temp(id)) if place == OwnerSlot::Temp(id)) {
                self.owned_scopes
                    .last_mut()
                    .expect("parent owner scope")
                    .push(place);
            } else if !(returning && self.counted_local(place).is_some()) {
                self.drop_place(place, span);
            }
        }
    }

    pub(super) fn drop_loop_owners(&mut self, depth: usize, span: Span) {
        for scope in (depth..self.owned_scopes.len()).rev() {
            for index in (0..self.owned_scopes[scope].len()).rev() {
                let place = self.owned_scopes[scope][index];
                self.drop_place(place, span);
            }
        }
    }

    fn drop_place(&mut self, place: OwnerSlot, span: Span) {
        let kind = match self.counted_local(place) {
            Some(local) => InstructionKind::Release { local },
            None => InstructionKind::DropOwned { place },
        };
        self.emit(span, kind);
    }

    fn counted_local(&self, place: OwnerSlot) -> Option<LocalId> {
        match place {
            OwnerSlot::Local(local) if self.locals[local.0].is_counted() => Some(local),
            _ => None,
        }
    }

    pub(super) fn own(&mut self, expr: &Expr, span: Span) -> Result<Value, LowerError> {
        let tissue = scalar(&self.native_ty(expr, span)?, span)?;
        let args = if self.empty_collection(expr, span) {
            Vec::new()
        } else {
            vec![self.required(expr, span)?]
        };
        self.allocate_owned(tissue, args, span)
    }

    pub(super) fn allocate_owned(
        &mut self,
        tissue: Scalar,
        args: Vec<Value>,
        span: Span,
    ) -> Result<Value, LowerError> {
        let owner = tissue
            .owned()
            .ok_or_else(|| unsupported(span, "tissue cannot be owned by the native runtime"))?;
        let intrinsic = match tissue {
            Scalar::Int | Scalar::Float | Scalar::Char | Scalar::Bool => Intrinsic::OwnBits,
            Scalar::Str => Intrinsic::OwnStr,
            Scalar::Record | Scalar::Option | Scalar::Result => Intrinsic::OwnAggregate,
            _ if tissue.vector_element().is_some() => Intrinsic::OwnVector,
            _ => Intrinsic::OwnCollection,
        };
        Ok(self
            .emit_call(Callee::Intrinsic(intrinsic), args, Some(owner), span)
            .expect("ownership produces a value"))
    }

    fn empty_collection(&self, expr: &Expr, span: Span) -> bool {
        let Expr::Call(callee, args) = expr else {
            return false;
        };
        let Expr::Path(path) = callee.as_ref() else {
            return false;
        };
        args.is_empty()
            && matches!(
                self.context.target(path, span),
                Some(Target::Builtin(
                    "Map::new" | "Set::new" | "Queue::new" | "Vec::new"
                ))
            )
    }

    pub(super) fn read_owned(&mut self, expr: &Expr, span: Span) -> Result<Value, LowerError> {
        let tissue = scalar(&self.native_ty(expr, span)?, span)?
            .owned_value()
            .ok_or_else(|| unsupported(span, "read requires a native owner"))?;
        let place = self.owner_place(expr, span)?;
        let out = self.temp(tissue);
        self.emit(span, InstructionKind::ReadOwned { out, place });
        Ok(Value::Temp(out))
    }

    pub(super) fn owner_place(&mut self, expr: &Expr, span: Span) -> Result<OwnerSlot, LowerError> {
        let referenced = |expr: &Expr| {
            Ok(matches!(
                scalar(&self.native_ty(expr, span)?, span)?,
                Scalar::MutOwnedRef(_)
            ))
        };
        let reference = match expr {
            Expr::Unary(UnaryOp::Deref, inner) if referenced(inner)? => Some(inner.as_ref()),
            _ if referenced(expr)? => Some(expr),
            _ => None,
        };
        if let Some(reference) = reference {
            return match self.required(reference, span)? {
                Value::Temp(id) => Ok(OwnerSlot::Through(id)),
                _ => Err(unsupported(span, "owned tissue requires an owner")),
            };
        }
        let place = match expr {
            Expr::Ident(name) => OwnerSlot::Local(self.local(name, span)?),
            _ => match self.required(expr, span)? {
                Value::Temp(id) => OwnerSlot::Temp(id),
                _ => return Err(unsupported(span, "owned tissue requires an owner")),
            },
        };
        Ok(place)
    }

    pub(super) fn vector_owner<'expr>(
        &self,
        receiver: &'expr Expr,
        span: Span,
    ) -> Result<Option<(&'expr Expr, Scalar)>, LowerError> {
        Ok(self
            .owner_receiver(receiver, span)?
            .and_then(|(owner, tissue)| tissue.vector_element().map(|element| (owner, element))))
    }

    pub(super) fn owner_receiver<'expr>(
        &self,
        receiver: &'expr Expr,
        span: Span,
    ) -> Result<Option<(&'expr Expr, Scalar)>, LowerError> {
        let owner = if let Expr::Unary(UnaryOp::Deref, inner) = receiver {
            inner
        } else {
            receiver
        };
        let tissue = scalar(&self.native_ty(owner, span)?, span)?;
        let tissue = tissue.referent().unwrap_or(tissue);
        Ok(tissue.owned_value().map(|tissue| (owner, tissue)))
    }

    pub(super) fn owned_vector_operation(
        &mut self,
        receiver: &Expr,
        element: Scalar,
        op: VectorOperation,
        args: &[Expr],
        span: Span,
    ) -> Result<Option<Value>, LowerError> {
        let place = self.owner_place(receiver, span)?;
        let (_, output) = op.signature(element);
        let out = output.map(|ty| self.temp(ty));
        let args = args
            .iter()
            .map(|arg| self.required(arg, span))
            .collect::<Result<_, _>>()?;
        self.emit(
            span,
            InstructionKind::OwnedVector {
                out,
                place,
                op,
                args,
            },
        );
        Ok(out.map(Value::Temp))
    }
}
