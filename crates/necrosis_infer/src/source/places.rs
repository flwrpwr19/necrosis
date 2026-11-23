//! Types and write permissions for storage locations.

use necrosis_diags::Span;
use necrosis_resolve::Target;
use necrosis_syntax::{Expr, UnaryOp};

use super::Checker;
use crate::Ty;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Access {
    Mutable,
    Immutable,
    Shared,
}

impl Access {
    fn through_ref(self, mutable: bool) -> Self {
        if mutable && self != Self::Shared {
            Self::Mutable
        } else {
            Self::Shared
        }
    }
}

struct Place {
    ty: Ty,
    access: Access,
    origin: Option<Span>,
}

impl Place {
    fn auto_deref(mut self) -> Self {
        loop {
            self.ty = match self.ty {
                Ty::Ref { mutable, inner } => {
                    self.access = self.access.through_ref(mutable);
                    *inner
                }
                Ty::Owned(inner) => *inner,
                _ => return self,
            };
        }
    }
}

impl Checker<'_> {
    pub(super) fn assignment(
        &mut self,
        left: &Expr,
        right: &Expr,
        span: Span,
        ret: Option<&Ty>,
    ) -> Option<Ty> {
        let actual = self.expr(right, span, ret);
        if !is_place(left) {
            self.type_error(
                span,
                "assignment requires a vessel as its destination".into(),
                None,
            );
            return None;
        }

        let place = self.place(left, span, ret)?;
        if place.access != Access::Mutable {
            let message = match named_path(left) {
                Some(path) => format!("cannot assign to immutable name `{}`", path.join("::")),
                None if place.access == Access::Shared => {
                    "cannot assign through a shared reference".into()
                }
                None => "cannot assign to an immutable place".into(),
            };
            self.type_error(span, message, place.origin);
            return None;
        }
        if matches!(self.solver.normalize(&place.ty), Ty::Slice(_)) {
            self.type_error(span, "cannot assign to a whole slice".into(), place.origin);
            return None;
        }
        self.check_pair(Some(&place.ty), actual.as_ref(), span, place.origin)
            .then_some(place.ty)
    }

    pub(super) fn borrow_mut(&mut self, value: &Expr, span: Span, ret: Option<&Ty>) -> Option<Ty> {
        if !is_place(value) {
            self.type_error(span, "mutable borrowing requires a place".into(), None);
            return None;
        }
        let place = self.place(value, span, ret)?;
        if place.access != Access::Mutable {
            self.type_error(
                span,
                "cannot borrow this place mutably".into(),
                place.origin,
            );
            return None;
        }
        Some(Ty::Ref {
            mutable: true,
            inner: Box::new(place.ty),
        })
    }

    fn place(&mut self, expr: &Expr, span: Span, ret: Option<&Ty>) -> Option<Place> {
        if let Some(path) = named_path(expr) {
            return self.named_place(path, span);
        }
        match expr {
            Expr::Field(base, name) => {
                let mut base = self.place_base(base, span, ret)?.auto_deref();
                base.ty = self.project_field(&base.ty, name, span)?;
                Some(base)
            }
            Expr::Index(base, index) => {
                let base = self.place_base(base, span, ret);
                let index = self.expr(index, span, ret);
                let (base, index) = base.zip(index)?;
                let mut base = base.auto_deref();
                base.ty = self.index_type(&base.ty, &index, span)?;
                Some(base)
            }
            Expr::Unary(UnaryOp::Deref, base) => {
                let mut base = self.place_base(base, span, ret)?;
                match base.ty {
                    Ty::Ref { mutable, inner } => {
                        base.access = base.access.through_ref(mutable);
                        base.ty = *inner;
                    }
                    Ty::Owned(inner) => base.ty = *inner,
                    Ty::Var(_) => return self.defer(span),
                    other => {
                        self.type_error(
                            span,
                            format!("cannot dereference tissue `{other}`"),
                            base.origin,
                        );
                        return None;
                    }
                }
                Some(base)
            }
            _ => unreachable!("place syntax checked by caller"),
        }
    }

    fn place_base(&mut self, expr: &Expr, span: Span, ret: Option<&Ty>) -> Option<Place> {
        let mut base = if is_place(expr) {
            self.place(expr, span, ret)?
        } else {
            Place {
                ty: self.expr(expr, span, ret)?,
                access: Access::Immutable,
                origin: None,
            }
        };
        base.ty = self.solver.normalize(&base.ty);
        Some(base)
    }

    fn named_place(&mut self, path: &[String], span: Span) -> Option<Place> {
        let local = if let [name] = path {
            self.locals.iter().rev().find_map(|frame| frame.get(name))
        } else {
            None
        };
        let mutable = match (local, self.target(path, span)) {
            (Some(local), _) => local.mutable,
            (None, Some(Target::Symbol(id))) => self.mutable_globals.contains(&id.0),
            _ => false,
        };
        let (ty, origin) = self.value(path, span)?;
        let access = if mutable {
            Access::Mutable
        } else {
            Access::Immutable
        };
        Some(Place { ty, access, origin })
    }
}

fn named_path(expr: &Expr) -> Option<&[String]> {
    match expr {
        Expr::Ident(name) => Some(std::slice::from_ref(name)),
        Expr::Path(path) => Some(path),
        _ => None,
    }
}

fn is_place(expr: &Expr) -> bool {
    matches!(
        expr,
        Expr::Ident(_)
            | Expr::Path(_)
            | Expr::Field(..)
            | Expr::Index(..)
            | Expr::Unary(UnaryOp::Deref, _)
    )
}
