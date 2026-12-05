//! Field-specific provenance for borrowed values in compound storage.

use std::ptr::NonNull;

use necrosis_diags::Span;
use necrosis_infer::Ty;
use necrosis_syntax::Expr;

use super::{Alias, EventKind, Lower};

impl Lower<'_> {
    pub(super) fn compound<'a>(
        &mut self,
        expression: &Expr,
        parts: impl Iterator<Item = (Vec<String>, &'a Expr)>,
        span: Span,
    ) -> Result<(), Span> {
        let mut held = Vec::new();
        for (fields, part) in parts {
            self.expr(part, span, true)?;
            if self.carries_reference(part, span) {
                if matches!(expression, Expr::Array(_))
                    && !matches!(self.inferred.expression(part), Some(Ty::Ref { .. }))
                {
                    return Err(span);
                }
                if let Some(origin) = self.reference_source(part, span)? {
                    held.push((fields, self.hold_reference(origin, span)));
                }
            }
        }
        if !held.is_empty() {
            let result = self.hold_reference(EventKind::Write, span);
            let mut temporaries = Vec::with_capacity(held.len());
            for (fields, source) in held {
                let alias = Alias::whole(source, false);
                self.place_event(result, fields, span, EventKind::ExtendAlias(alias));
                temporaries.push(source);
            }
            self.compound_results
                .insert(NonNull::from(expression), result);
            self.release_arguments(temporaries, span);
        }
        Ok(())
    }

    pub(super) fn carries_loan(&self, ty: &Ty) -> bool {
        crate::references::contains_reference(self.inferred, ty)
    }
}
