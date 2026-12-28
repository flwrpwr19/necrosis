use necrosis_diags::Span;
use necrosis_syntax::{BinOp, Expr, UnaryOp};

use super::{bounds::Bound, Checker};
use crate::Ty;

impl Checker<'_> {
    pub(super) fn unary(
        &mut self,
        op: UnaryOp,
        value: &Expr,
        span: Span,
        ret: Option<&Ty>,
    ) -> Option<Ty> {
        if op == UnaryOp::RefMut {
            return self.borrow_mut(value, span, ret);
        }
        let ty = self.expr(value, span, ret)?;
        match op {
            UnaryOp::Owned => Some(Ty::Owned(Box::new(ty))),
            UnaryOp::Ref => Some(Ty::Ref {
                mutable: false,
                inner: Box::new(ty),
            }),
            UnaryOp::RefMut => unreachable!("mutable borrow handled separately"),
            UnaryOp::Not => self
                .check_pair(Some(&Ty::Bool), Some(&ty), span, None)
                .then_some(Ty::Bool),
            UnaryOp::Neg => {
                let ty = self.pulse_value(ty);
                self.validate_operand(
                    &self.solver.normalize(&ty),
                    numeric,
                    "unary `-` requires int or float",
                    span,
                )?;
                Some(ty)
            }
            UnaryOp::Deref => match self.solver.normalize(&ty) {
                Ty::Ref { mutable: true, .. }
                    if !self.derived_effect("read an exclusive reference", span, None) =>
                {
                    None
                }
                Ty::Ref { inner, .. } | Ty::Owned(inner) => Some(*inner),
                Ty::Var(_) => self.defer(span),
                other => {
                    self.type_error(span, format!("cannot dereference tissue `{other}`"), None);
                    None
                }
            },
        }
    }

    pub(super) fn binary(
        &mut self,
        op: BinOp,
        left: &Expr,
        right: &Expr,
        span: Span,
        ret: Option<&Ty>,
    ) -> Option<Ty> {
        if op == BinOp::Assign {
            return self.assignment(left, right, span, ret);
        }
        let lhs = self.expr(left, span, ret);
        let rhs = self.expr(right, span, ret);
        let (lhs, rhs) = lhs.zip(rhs)?;
        let (lhs, rhs) = (self.pulse_value(lhs), self.pulse_value(rhs));

        let (valid, message, boolean): (fn(&Ty) -> bool, &str, bool) = match op {
            BinOp::And | BinOp::Or => {
                let left_ok = self.check_pair(Some(&Ty::Bool), Some(&lhs), span, None);
                let right_ok = self.check_pair(Some(&Ty::Bool), Some(&rhs), span, None);
                return (left_ok && right_ok).then_some(Ty::Bool);
            }
            BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Rem => {
                (numeric, "arithmetic requires int or float", false)
            }
            BinOp::BitAnd | BinOp::BitOr | BinOp::BitXor | BinOp::Shl | BinOp::Shr => {
                (integer, "arithmetic requires int or float", false)
            }
            BinOp::Concat => (concatenable, "`++` requires strings or vectors", false),
            BinOp::Eq | BinOp::Neq => (
                equatable,
                "equality requires comparable primitive tissues",
                true,
            ),
            BinOp::Lt | BinOp::Gt | BinOp::Le | BinOp::Ge => (
                ordered,
                "ordering requires comparable ordered tissues",
                true,
            ),
            BinOp::Assign => unreachable!("assignment handled separately"),
        };

        let left = self.solver.normalize(&lhs);
        let right = self.solver.normalize(&rhs);
        if let (Ty::Var(_), Ty::Var(_)) = (&left, &right) {
            return self.defer(span);
        }
        for ty in [&left, &right] {
            let bounded_comparison = match op {
                BinOp::Eq | BinOp::Neq => self.supports_bound(ty, &Bound::Eq),
                BinOp::Lt | BinOp::Gt | BinOp::Le | BinOp::Ge => {
                    self.supports_bound(ty, &Bound::Ord)
                }
                _ => false,
            };
            if !matches!(ty, Ty::Var(_)) && !bounded_comparison {
                self.validate_operand(ty, valid, message, span)?;
            }
        }
        self.check_pair(Some(&lhs), Some(&rhs), span, None)
            .then_some(if boolean { Ty::Bool } else { lhs })
    }

    fn validate_operand(
        &mut self,
        ty: &Ty,
        valid: fn(&Ty) -> bool,
        message: &str,
        span: Span,
    ) -> Option<()> {
        if matches!(ty, Ty::Var(_)) {
            return self.defer(span);
        }
        if valid(ty) {
            Some(())
        } else {
            self.type_error(span, format!("{message}, found `{ty}`"), None);
            None
        }
    }

    pub(super) fn range(
        &mut self,
        start: &Expr,
        end: &Expr,
        span: Span,
        ret: Option<&Ty>,
    ) -> Option<Ty> {
        let start = self.expr(start, span, ret);
        let end = self.expr(end, span, ret);
        let start_ok = self.check_pair(Some(&Ty::Int), start.as_ref(), span, None);
        let end_ok = self.check_pair(Some(&Ty::Int), end.as_ref(), span, None);
        (start_ok && end_ok).then_some(Ty::Range(Box::new(Ty::Int)))
    }

    pub(super) fn index(
        &mut self,
        base: &Expr,
        index: &Expr,
        span: Span,
        ret: Option<&Ty>,
    ) -> Option<Ty> {
        let base = self.expr(base, span, ret);
        let index = self.expr(index, span, ret);
        let (base, index) = base.zip(index)?;
        let base = self.solver.normalize(&base);
        let mut base = &base;
        while let Ty::Ref { inner, .. } | Ty::Owned(inner) = base {
            base = inner;
        }
        self.index_type(base, &index, span)
    }

    pub(super) fn index_type(&mut self, base: &Ty, index: &Ty, span: Span) -> Option<Ty> {
        let element = match self.solver.normalize(base) {
            Ty::Array(element, _) | Ty::Vec(element) | Ty::Slice(element) => element,
            Ty::Var(_) => return self.defer(span),
            other => {
                self.type_error(span, format!("cannot index tissue `{other}`"), None);
                return None;
            }
        };
        if matches!(self.solver.normalize(index), Ty::Range(_)) {
            Some(Ty::Slice(element))
        } else {
            self.check_pair(Some(&Ty::Int), Some(index), span, None)
                .then_some(*element)
        }
    }

    pub(super) fn iteration_item(&mut self, ty: &Ty, span: Span) -> Option<Ty> {
        match self.solver.normalize(ty) {
            Ty::Range(item) | Ty::Array(item, _) | Ty::Vec(item) | Ty::Slice(item) => Some(*item),
            Ty::Ref { mutable, inner } => match *inner {
                Ty::Array(item, _) | Ty::Slice(item) | Ty::Vec(item) => Some(Ty::Ref {
                    mutable,
                    inner: item,
                }),
                _ => self.defer(span),
            },
            receiver => self.iterator_item(&receiver, span),
        }
    }
}

fn integer(ty: &Ty) -> bool {
    matches!(ty, Ty::Int)
}

fn numeric(ty: &Ty) -> bool {
    matches!(ty, Ty::Int | Ty::Float)
}

pub(super) fn ordered(ty: &Ty) -> bool {
    numeric(ty) || matches!(ty, Ty::Char | Ty::Str | Ty::Length | Ty::Duration)
}

pub(super) fn equatable(ty: &Ty) -> bool {
    ordered(ty) || matches!(ty, Ty::Bool | Ty::Color)
}

fn concatenable(ty: &Ty) -> bool {
    matches!(ty, Ty::Str | Ty::Vec(_))
}
