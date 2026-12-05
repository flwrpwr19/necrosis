use necrosis_diags::Span;
use necrosis_syntax::{format_fragments, Expr};

use super::{unsupported, Builder, LowerError};
use crate::{Callee, Intrinsic, Scalar, Terminator, Value};

impl Builder<'_> {
    pub(super) fn panic(&mut self, args: &[Expr], span: Span) -> Result<Option<Value>, LowerError> {
        let message = if let [message] = args {
            self.expression(message, span)?
        } else {
            self.format(args, span)?
        };
        if let Some(message) = message {
            self.finish(Terminator::Panic(message));
        }
        Ok(None)
    }

    pub(super) fn format(
        &mut self,
        args: &[Expr],
        span: Span,
    ) -> Result<Option<Value>, LowerError> {
        let Some((Expr::Str(template), arguments)) = args.split_first() else {
            return Err(unsupported(
                span,
                "formatting requires a string literal template",
            ));
        };
        let fragments = format_fragments(template, arguments.len())
            .map_err(|message| unsupported(span, message))?;
        if arguments.is_empty() {
            return Ok(Some(self.string(&fragments[0], span)));
        }
        let pieces = self.result_intrinsic(Intrinsic::StrVecNew, Vec::new(), Scalar::StrVec, span);
        for (fragment, argument) in fragments.iter().zip(arguments) {
            self.format_fragment(pieces, fragment, span);
            let Some(value) = self.expression(argument, span)? else {
                if self.current.is_none() {
                    return Ok(None);
                }
                return Err(unsupported(span, "format argument has no native value"));
            };
            let display = self.result_intrinsic(Intrinsic::Display, vec![value], Scalar::Str, span);
            self.emit_call(
                Callee::Intrinsic(Intrinsic::StrVecPush),
                vec![pieces, display],
                None,
                span,
            );
        }
        self.format_fragment(
            pieces,
            fragments.last().expect("format has a final fragment"),
            span,
        );
        Ok(Some(self.result_intrinsic(
            Intrinsic::FormatJoin,
            vec![pieces],
            Scalar::Str,
            span,
        )))
    }

    fn format_fragment(&mut self, pieces: Value, text: &str, span: Span) {
        if !text.is_empty() {
            let value = self.string(text, span);
            self.emit_call(
                Callee::Intrinsic(Intrinsic::StrVecPush),
                vec![pieces, value],
                None,
                span,
            );
        }
    }
}
