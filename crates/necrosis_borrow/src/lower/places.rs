//! Lower named fields and indexed storage to ownership places.

use necrosis_diags::Span;
use necrosis_infer::{MethodReceiver, Ty};
use necrosis_syntax::{BinOp, Expr, UnaryOp};

use super::{Alias, BindingId, EventKind, Loan, Lower};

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
                let exclusive_slot = match (&place.ty, index.as_ref()) {
                    (Ty::Array(item, _), Expr::Int(index))
                        if matches!(item.as_ref(), Ty::Ref { mutable: true, .. })
                            && !place.indexed
                            && !place.indirect
                            && *index >= 0 =>
                    {
                        Some(index.to_string())
                    }
                    _ => None,
                };
                let (Ty::Array(item, _) | Ty::Slice(item) | Ty::Vec(item)) = place.ty else {
                    return Err(span);
                };
                place.ty = if matches!(index.as_ref(), Expr::Range(..)) {
                    Ty::Slice(item)
                } else {
                    *item
                };
                if let Some(slot) = exclusive_slot {
                    place.fields.push(slot);
                } else {
                    place.indexed = true;
                }
                Ok(place)
            }
            Expr::Unary(UnaryOp::Deref, inner) => {
                let mut place = self.projected(inner, span)?;
                match place.ty {
                    Ty::Ref { inner, .. } => {
                        place.indirect = true;
                        place.ty = *inner;
                    }
                    Ty::Owned(inner) => place.ty = *inner,
                    _ => return Err(span),
                }
                Ok(place)
            }
            _ => Err(span),
        }
    }

    pub(super) fn projected_root(&self, expr: &Expr) -> Option<BindingId> {
        match expr {
            Expr::Ident(name) => self.binding(name),
            Expr::Field(base, _) | Expr::Index(base, _) | Expr::Unary(UnaryOp::Deref, base) => {
                self.projected_root(base)
            }
            _ => None,
        }
    }

    pub(super) fn projection_source(
        &self,
        expr: &Expr,
        span: Span,
    ) -> Result<Option<EventKind>, Span> {
        let place = self.projected(expr, span)?;
        if !self.graph.bindings[place.binding].holds_loan {
            return Err(span);
        }
        if place.indexed {
            let Expr::Index(base, _) = expr else {
                return Err(span);
            };
            let mut container = self.projected(base, span)?;
            container.auto_deref();
            if !matches!(container.ty, Ty::Array(..))
                || !matches!(place.ty, Ty::Ref { mutable: false, .. })
            {
                return Err(span);
            }
        }
        let moved =
            !place.indexed && !place.indirect && !self.inferred.is_copy(&place.ty).ok_or(span)?;
        Ok(Some(EventKind::StoreAlias(Alias {
            source: place.binding,
            fields: place.fields,
            moved,
            flatten: place.indirect,
        })))
    }

    fn index_operands(&mut self, expr: &Expr, span: Span) -> Result<(), Span> {
        match expr {
            Expr::Index(base, index) => {
                self.index_operands(base, span)?;
                self.expr(index, span, true)?;
            }
            Expr::Field(base, _) | Expr::Unary(UnaryOp::Deref, base) => {
                self.index_operands(base, span)?;
            }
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
        let kind = if consume && !self.inferred.is_copy(&place.ty).ok_or(span)? {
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

    pub(super) fn write_projection(
        &mut self,
        expr: &Expr,
        value: &Expr,
        span: Span,
    ) -> Result<(), Span> {
        let place = self.projected(expr, span)?;
        self.index_operands(expr, span)?;
        let through_alias = place.indirect || place.indexed;
        let kind = if self.carries_reference(value, span) {
            // Updating provenance requires a unique destination path.
            if through_alias || !matches!(expr, Expr::Field(..) | Expr::Index(..)) {
                return Err(span);
            }
            self.reference_source(value, span)?
                .unwrap_or(EventKind::Write)
        } else if through_alias {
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
        if matches!(
            expr,
            Expr::Ident(_) | Expr::Field(..) | Expr::Index(..) | Expr::Unary(UnaryOp::Deref, _)
        ) {
            if self.projected_root(expr).is_none() {
                return if matches!(expr, Expr::Ident(_)) {
                    Ok(())
                } else {
                    Err(span)
                };
            }
            let place = self.projected(expr, span)?;
            self.index_operands(expr, span)?;
            let kind = if mutable {
                EventKind::MutBorrow
            } else {
                EventKind::Read
            };
            self.place_event(place.binding, place.fields, span, kind);
        } else if matches!(expr, Expr::Path(_)) {
            return Ok(());
        } else if mutable || !produces_value(expr) || self.carries_reference(expr, span) {
            return Err(span);
        } else {
            self.expr(expr, span, true)?;
        }
        Ok(())
    }

    /// Give a borrowed intermediate value an unnamed lender. Like a vessel,
    /// it lives until the end of the enclosing block.
    fn temporary(&mut self, span: Span) -> BindingId {
        let id = self.hold_reference(EventKind::Write, span);
        let scope = self.scopes.last_mut().expect("lexical scope");
        scope.declared.push(id);
        id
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
        if constant(expr) {
            return Ok(None);
        }
        if produces_value(expr) {
            let place = Place {
                binding: self.temporary(span),
                fields: Vec::new(),
                ty: Ty::Void,
                indirect: false,
                indexed: false,
            };
            let loan = self.new_loan(&place, span, mutable);
            return Ok(Some(EventKind::StoreBorrow(loan)));
        }
        let place = self.projected(expr, span)?;
        let loan = self.new_loan(&place, span, mutable);
        Ok(Some(EventKind::StoreBorrow(loan)))
    }

    fn new_loan(&mut self, place: &Place, span: Span, mutable: bool) -> usize {
        let id = self.graph.loans.len();
        self.graph.loans.push(Loan {
            lender: place.binding,
            fields: place.fields.clone(),
            origin: span,
            mutable,
            indirect: place.indirect,
        });
        id
    }

    pub(super) fn escape_borrow(&mut self, expr: &Expr, span: Span) -> Result<(), Span> {
        if self.projected_root(expr).is_some() {
            let place = self.projected(expr, span)?;
            let kind = EventKind::EscapeBorrow {
                indirect: place.indirect,
            };
            self.place_event(place.binding, place.fields, span, kind);
        } else if produces_value(expr) && !constant(expr) {
            let lender = self.temporary(span);
            self.event(lender, span, EventKind::EscapeBorrow { indirect: false });
        }
        Ok(())
    }

    pub(super) fn method_call(
        &mut self,
        receiver: &Expr,
        name: &str,
        args: &[Expr],
        span: Span,
    ) -> Result<(), Span> {
        let storage = receiver_storage(receiver);
        let place = self.projected(storage, span).ok();
        let (mode, result) = self
            .inferred
            .method_signature(span, name, place.as_ref().map(|place| &place.ty))
            .ok_or(span)?;
        if stores_collection_items(
            place
                .as_ref()
                .map(|place| &place.ty)
                .or_else(|| self.inferred.expression(receiver)),
            name,
        ) && args.iter().any(|arg| self.carries_reference(arg, span))
        {
            return Err(span);
        }
        if self.carries_loan(result)
            && (mode == MethodReceiver::Value
                || place.is_none()
                || args.iter().any(|arg| self.carries_reference(arg, span)))
        {
            return Err(span);
        }
        let mut reservation = None;
        let mut receiver_holder = None;
        if mode == MethodReceiver::Value {
            self.expr(receiver, span, true)?;
        } else if let Some(mut place) = place {
            place.auto_deref();
            self.index_operands(storage, span)?;
            let explicit = !std::ptr::eq(storage, receiver);
            let exclusive = matches!(receiver, Expr::Unary(UnaryOp::RefMut, _));
            let two_phase = !explicit && mode == MethodReceiver::Mutable;
            let event = if two_phase {
                EventKind::ReserveBorrow
            } else if exclusive {
                EventKind::MutBorrow
            } else {
                EventKind::Read
            };
            self.place_event(place.binding, place.fields.clone(), span, event);
            let loan = self.new_loan(&place, span, exclusive);
            receiver_holder = Some(self.hold_reference(EventKind::StoreBorrow(loan), span));
            if two_phase {
                reservation = Some((place, loan));
            }
        } else {
            self.expr(receiver, span, false)?;
        }
        let mut held: Vec<_> = self
            .call_arguments(args, span)?
            .into_iter()
            .flatten()
            .collect();
        held.extend(receiver_holder);
        if let Some((place, loan)) = reservation {
            self.place_event(
                place.binding,
                place.fields,
                span,
                EventKind::ActivateBorrow(loan),
            );
        }
        self.release_arguments(held, span);
        Ok(())
    }

    pub(super) fn method_result(&self, receiver: &Expr, name: &str, span: Span) -> Option<&Ty> {
        let place = self.projected(receiver_storage(receiver), span).ok();
        self.inferred
            .method_signature(span, name, place.as_ref().map(|place| &place.ty))
            .map(|(_, result)| result)
    }

    pub(super) fn method_result_source(
        &mut self,
        receiver: &Expr,
        name: &str,
        args: &[Expr],
        span: Span,
    ) -> Result<Option<EventKind>, Span> {
        let mut place = self.projected(receiver_storage(receiver), span)?;
        let (mode, result) = self
            .inferred
            .method_signature(span, name, Some(&place.ty))
            .ok_or(span)?;
        if !self.carries_loan(result) {
            return Ok(None);
        }
        if mode == MethodReceiver::Value || args.iter().any(|arg| self.carries_reference(arg, span))
        {
            return Err(span);
        }
        let mutable = mode == MethodReceiver::Mutable;
        place.auto_deref();
        Ok(Some(EventKind::StoreBorrow(
            self.new_loan(&place, span, mutable),
        )))
    }
}

/// Literals live as long as the program, so a borrow of one needs no lender.
fn constant(expr: &Expr) -> bool {
    matches!(
        expr,
        Expr::Int(_)
            | Expr::Float(_)
            | Expr::Bool(_)
            | Expr::Char(_)
            | Expr::Str(_)
            | Expr::Color(_)
            | Expr::Length(..)
            | Expr::Duration(..)
    )
}

/// Whether evaluating this expression makes a new value instead of naming
/// a place. Borrowing through control flow is not checked yet.
fn produces_value(expr: &Expr) -> bool {
    constant(expr)
        || matches!(
            expr,
            Expr::Call(..)
                | Expr::Method(..)
                | Expr::Unary(UnaryOp::Neg | UnaryOp::Not, _)
                | Expr::Tuple(_)
                | Expr::Array(_)
                | Expr::Struct(..)
                | Expr::Record(_)
        )
        || matches!(expr, Expr::Binary(op, ..) if *op != BinOp::Assign)
}

fn stores_collection_items(ty: Option<&Ty>, name: &str) -> bool {
    let Some(mut ty) = ty else { return false };
    while let Ty::Ref { inner, .. } | Ty::Owned(inner) = ty {
        ty = inner;
    }
    matches!(
        (ty, name),
        (Ty::Vec(_) | Ty::Queue(_), "push") | (Ty::Map(..) | Ty::Set(_), "insert")
    )
}

fn receiver_storage(receiver: &Expr) -> &Expr {
    match receiver {
        Expr::Unary(UnaryOp::Ref | UnaryOp::RefMut, operand) => operand,
        _ => receiver,
    }
}
