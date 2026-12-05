use necrosis_diags::Span;
use necrosis_syntax::{format_fragments, Expr};

use super::Checker;
use crate::Ty;

impl Checker<'_> {
    pub(super) fn check_format(
        &mut self,
        args: &[Expr],
        output: Ty,
        span: Span,
        ret: Option<&Ty>,
    ) -> Option<Ty> {
        let Some((template @ Expr::Str(text), values)) = args.split_first() else {
            self.type_error(
                span,
                "formatting requires a string literal template".into(),
                None,
            );
            return None;
        };
        if let Err(message) = format_fragments(text, values.len()) {
            self.type_error(span, message, None);
            return None;
        }
        self.expr(template, span, ret)?;
        let mut diverges = false;
        for value in values {
            let ty = self.expr(value, span, ret)?;
            match self.solver.normalize(&ty) {
                Ty::Int | Ty::Bool | Ty::Str => {}
                Ty::Never => diverges = true,
                found => {
                    self.type_error(
                        span,
                        format!(
                            "format argument must have tissue int, bool, or str, found `{found}`"
                        ),
                        None,
                    );
                    return None;
                }
            }
        }
        Some(if diverges { Ty::Never } else { output })
    }
}
