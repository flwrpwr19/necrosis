//! Lower named fields and indexed storage to ownership places.

use necrosis_diags::Span;
use necrosis_infer::Ty;
use necrosis_syntax::Expr;

use super::{copy_type, BindingId, EventKind, Loan, Lower};

struct Place {
    binding: BindingId,
    fields: Vec<String>,
    ty: Ty,
    indirect: bool,
    // Indexes may alias. Keep the containing field as the tracked place,
    // and avoid moving out of an element or treating a write as a full reset.
    indexed: bool,
}

impl Place {
    fn auto_deref(&mut self) {
        while let Ty::Ref { .. } | Ty::Owned(_) = self.ty {
            match std::mem::replace(&mut self.ty, Ty::Void) {
                Ty::Ref { inner, .. } => {
                    self.indirect = true;
                    self.ty = *inner;
                }
                Ty::Owned(inner) => self.ty = *inner,
                _ => unreachable!("dereferenceable type"),
            }
        }
    }
}

impl Lower<'_> {
    fn projected(&self, expr: &Expr, span: Span) -> Result<Place, Span> {
        match expr {
            Expr::Ident(name) => {
                let binding = self.binding(name).ok_or(span)?;
                Ok(Place {
                    binding,
                    fields: Vec::new(),
                    ty: self.graph.bindings[binding].ty.clone(),
                    indirect: false,
                    indexed: false,
                })
            }
            Expr::Field(base, name) => {
                let mut place = self.projected(base, span)?;
                place.auto_deref();
                place.ty = self.inferred.field(&place.ty, name).ok_or(span)?;
                if !place.indexed && !place.indirect {
                    place.fields.push(name.clone());
                }
                Ok(place)
            }
            Expr::Index(base, index) => {
                let mut place = self.projected(base, span)?;
                place.auto_deref();
                let (Ty::Array(item, _) | Ty::Slice(item) | Ty::Vec(item)) = place.ty else {
                    return Err(span);
                };
                place.ty = if matches!(index.as_ref(), Expr::Range(..)) {
                    Ty::Slice(item)
                } else {
                    *item
                };
                place.indexed = true;
                Ok(place)
            }
            _ => Err(span),
        }
    }

    pub(super) fn projected_root(&self, expr: &Expr) -> Option<BindingId> {
        match expr {
            Expr::Ident(name) => self.binding(name),
            Expr::Field(base, _) | Expr::Index(base, _) => self.projected_root(base),
            _ => None,
        }
    }

    fn index_operands(&mut self, expr: &Expr, span: Span) -> Result<(), Span> {
        match expr {
            Expr::Index(base, index) => {
                self.index_operands(base, span)?;
                self.expr(index, span, true)?;
            }
            Expr::Field(base, _) => self.index_operands(base, span)?,
            _ => {}
        }
        Ok(())
    }

    pub(super) fn read_projection(
        &mut self,
        expr: &Expr,
        span: Span,
        consume: bool,
    ) -> Result<(), Span> {
        let place = self.projected(expr, span)?;
        self.index_operands(expr, span)?;
        let kind = if consume && !copy_type(&place.ty).ok_or(span)? {
            if place.indexed || place.indirect {
                return Err(span);
            }
            EventKind::Move
        } else {
            EventKind::Read
        };
        self.place_event(place.binding, place.fields, span, kind);
        Ok(())
    }

    pub(super) fn write_projection(&mut self, expr: &Expr, span: Span) -> Result<(), Span> {
        let place = self.projected(expr, span)?;
        self.index_operands(expr, span)?;
        let kind = if place.indirect || place.indexed {
            EventKind::DerefWrite
        } else {
            EventKind::Write
        };
        self.place_event(place.binding, place.fields, span, kind);
        Ok(())
    }

    pub(super) fn read_borrow(
        &mut self,
        expr: &Expr,
        span: Span,
        mutable: bool,
    ) -> Result<(), Span> {
        if matches!(expr, Expr::Ident(_) | Expr::Field(..) | Expr::Index(..)) {
            if self.projected_root(expr).is_none() {
                return if matches!(expr, Expr::Ident(_)) {
                    Ok(())
                } else {
                    Err(span)
                };
            }
            let place = self.projected(expr, span)?;
            if place.indirect {
                return Err(span);
            }
            self.index_operands(expr, span)?;
            let kind = if mutable {
                EventKind::MutBorrow
            } else {
                EventKind::Read
            };
            self.place_event(place.binding, place.fields, span, kind);
        } else if matches!(expr, Expr::Path(_)) {
            return Ok(());
        } else {
            return Err(span);
        }
        Ok(())
    }

    pub(super) fn loan_source(
        &mut self,
        expr: &Expr,
        span: Span,
        mutable: bool,
    ) -> Result<Option<EventKind>, Span> {
        if matches!(expr, Expr::Ident(_) | Expr::Path(_)) && self.projected_root(expr).is_none() {
            return Ok(None);
        }
        let place = self.projected(expr, span)?;
        if place.indirect || matches!(place.ty, Ty::Ref { .. }) {
            return Err(span);
        }
        let id = self.graph.loans.len();
        self.graph.loans.push(Loan {
            lender: place.binding,
            fields: place.fields,
            origin: span,
            mutable,
        });
        Ok(Some(EventKind::StoreBorrow(id)))
    }
}
