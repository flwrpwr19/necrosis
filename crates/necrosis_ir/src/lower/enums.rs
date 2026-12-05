use necrosis_diags::Span;
use necrosis_infer::Ty;
use necrosis_resolve::SymbolId;
use necrosis_syntax::{Expr, Pattern};

use super::{payload_tissue, unsupported, Builder, LowerError};
use crate::{Binary, BlockId, Scalar, Value};

impl Builder<'_> {
    pub(super) fn construct_enum(
        &mut self,
        ordinal: usize,
        arguments: &[Expr],
        span: Span,
    ) -> Result<Option<Value>, LowerError> {
        // Slot zero holds the discriminant. Payloads use the same checked
        // storage as record fields, in the constructor's argument order.
        let mut values = vec![discriminant(ordinal, span)?];
        for argument in arguments {
            let Some(value) = self.payload_value(argument, span)? else {
                return Ok(None);
            };
            values.push(value);
        }
        self.pack_record(values.into_iter(), span).map(Some)
    }

    pub(super) fn enum_pattern(
        &mut self,
        variant: (SymbolId, usize),
        fields: &[Pattern],
        ty: &Ty,
        input: Value,
        otherwise: &mut Option<BlockId>,
        span: Span,
    ) -> Result<(), LowerError> {
        let (owner, ordinal) = variant;
        if !matches!(ty, Ty::Named(id, _) if *id == owner) {
            return Err(unsupported(
                span,
                "enum variant does not belong to the matched tissue",
            ));
        }
        let payload = self
            .context
            .inferred
            .variant_payload(ty, ordinal)
            .ok_or_else(|| unsupported(span, "enum variant has no native payload layout"))?;
        if fields.len() != payload.len() {
            return Err(unsupported(
                span,
                "enum pattern has the wrong payload count",
            ));
        }

        let tag = self.load_record_slot(input, 0, Scalar::Int, span)?;
        let expected = discriminant(ordinal, span)?;
        let condition = self.binary(Binary::Eq, Scalar::Bool, tag, expected, span);
        self.require_pattern(condition, true, otherwise);
        for (index, (pattern, tissue)) in fields.iter().zip(&payload).enumerate() {
            if matches!(pattern, Pattern::Wildcard)
                || matches!(pattern, Pattern::Tuple(items) if items.is_empty())
            {
                continue;
            }
            let value =
                self.load_record_slot(input, index + 1, payload_tissue(tissue, span)?, span)?;
            self.payload_pattern(pattern, tissue, value, otherwise, span)?;
        }
        Ok(())
    }
}

fn discriminant(ordinal: usize, span: Span) -> Result<Value, LowerError> {
    i64::try_from(ordinal)
        .map(Value::Int)
        .map_err(|_| unsupported(span, "enum exceeds native discriminant range"))
}
