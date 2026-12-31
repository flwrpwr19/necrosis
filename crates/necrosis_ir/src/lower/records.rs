use std::collections::BTreeMap;

use necrosis_diags::Span;
use necrosis_infer::Ty;
use necrosis_syntax::{Expr, Pattern};

use super::{payload_tissue, scalar, unsupported, Builder, LowerError};
use crate::{BlockId, Callee, InstructionKind, Intrinsic, Scalar, Value};

impl Builder<'_> {
    pub(super) fn record_fields(
        &self,
        mut ty: &Ty,
        span: Span,
    ) -> Result<Vec<(String, Ty)>, LowerError> {
        while let Ty::Ref { inner, .. } | Ty::Owned(inner) = ty {
            ty = inner;
        }
        let fields = self
            .context
            .inferred
            .fields(ty)
            .ok_or_else(|| unsupported(span, "field access requires a named record"))?;
        for (_, field) in &fields {
            field_tissue(field, span)?;
        }
        Ok(fields)
    }

    pub(super) fn record(
        &mut self,
        expression: &Expr,
        initializers: &[(String, Expr)],
        span: Span,
    ) -> Result<Value, LowerError> {
        let layout = self.record_fields(&self.native_ty(expression, span)?, span)?;
        let mut values = BTreeMap::new();
        for (name, initializer) in initializers {
            values.insert(name, self.required(initializer, span)?);
        }
        // Evaluate source effects in initializer order; store in declaration order.
        self.pack_record(layout.iter().map(|(name, _)| values[name]), span)
    }

    pub(super) fn pack_record(
        &mut self,
        values: impl ExactSizeIterator<Item = Value>,
        span: Span,
    ) -> Result<Value, LowerError> {
        let values: Vec<_> = values.collect();
        let record = if values.iter().any(
            |value| matches!(value, Value::Temp(id) if self.temporaries[id.0].referent().is_some()),
        ) {
            Scalar::LocalRecord
        } else {
            Scalar::Record
        };
        self.pack_record_with_tissue(values, record, span)
    }

    pub(super) fn pack_record_with_tissue(
        &mut self,
        values: Vec<Value>,
        record: Scalar,
        span: Span,
    ) -> Result<Value, LowerError> {
        let handle = self
            .emit_call(
                Callee::Intrinsic(Intrinsic::RecordNew),
                vec![Value::Int(index_value(values.len(), span)?)],
                Some(record),
                span,
            )
            .expect("record storage has a result");
        for (index, value) in values.into_iter().enumerate() {
            self.emit_call(
                Callee::Intrinsic(Intrinsic::RecordSet),
                vec![handle, Value::Int(index_value(index, span)?), value],
                None,
                span,
            );
        }
        Ok(handle)
    }

    pub(super) fn tuple(
        &mut self,
        items: &[Expr],
        span: Span,
    ) -> Result<Option<Value>, LowerError> {
        if items.is_empty() {
            return Ok(None);
        }
        let mut values = Vec::with_capacity(items.len());
        for item in items {
            if mutable_field(&self.native_ty(item, span)?) {
                values.push(self.required(item, span)?);
                continue;
            }
            let Some(value) = self.payload_value(item, span)? else {
                return Ok(None);
            };
            values.push(value);
        }
        self.pack_record(values.into_iter(), span).map(Some)
    }

    pub(super) fn tuple_pattern(
        &mut self,
        patterns: &[Pattern],
        ty: &Ty,
        input: Value,
        otherwise: &mut Option<BlockId>,
        span: Span,
    ) -> Result<(), LowerError> {
        if *ty == Ty::Void && patterns.is_empty() {
            return Ok(());
        }
        let Ty::Tuple(items) = ty else {
            return Err(unsupported(span, "tuple pattern requires a tuple"));
        };
        if items.len() != patterns.len() {
            return Err(unsupported(
                span,
                "tuple pattern has the wrong element count",
            ));
        }
        for (index, (pattern, tissue)) in patterns.iter().zip(items).enumerate() {
            if !matches!(pattern, Pattern::Wildcard) {
                let value =
                    self.load_record_slot(input, index, tuple_element_tissue(tissue, span)?, span)?;
                self.payload_pattern(pattern, tissue, value, otherwise, span)?;
            }
        }
        Ok(())
    }

    pub(super) fn record_field(
        &mut self,
        base: &Expr,
        field: &str,
        span: Span,
    ) -> Result<Value, LowerError> {
        let layout = self.record_fields(&self.native_ty(base, span)?, span)?;
        let handle = if let Some((owner, Scalar::Record)) = self.owner_receiver(base, span)? {
            self.read_owned(owner, span)?
        } else {
            self.dereference(base, span)?
        };
        self.project_record_field(&layout, handle, field, span)
            .map(|(value, _)| value)
    }

    pub(super) fn replace_record_field(
        &mut self,
        base: &Expr,
        field: &str,
        replacement: Value,
        span: Span,
    ) -> Result<(), LowerError> {
        let tissue = self.native_ty(base, span)?;
        let through_ref = scalar(&tissue, span)? == Scalar::MutRecordRef;
        let fields = self.record_fields(&tissue, span)?;
        let owned_place = self
            .owner_receiver(base, span)?
            .filter(|(_, ty)| *ty == Scalar::Record);
        let owner = if let Some((expression, _)) = owned_place {
            self.read_owned(expression, span)?
        } else {
            self.required(base, span)?
        };
        let old = if through_ref {
            let out = self.temp(Scalar::Record);
            self.emit(
                span,
                InstructionKind::LoadRef {
                    out,
                    reference: owner,
                },
            );
            Value::Temp(out)
        } else {
            owner
        };
        let mut values = Vec::with_capacity(fields.len());
        for (index, (name, ty)) in fields.iter().enumerate() {
            values.push(if name == field {
                replacement
            } else {
                self.load_record_slot(old, index, field_tissue(ty, span)?, span)?
            });
        }
        // Records can be copied by sharing an immutable handle. Build the
        // replacement before storing it so a prior copy retains its fields.
        let updated = self.pack_record(values.into_iter(), span)?;
        if through_ref {
            self.emit(
                span,
                InstructionKind::StoreRef {
                    reference: owner,
                    value: updated,
                },
            );
        } else if let Some((expression, _)) = owned_place {
            let updated = self.allocate_owned(Scalar::Record, vec![updated], span)?;
            self.assign_value(expression, updated, span)?;
        } else {
            self.assign_value(base, updated, span)?;
        }
        Ok(())
    }

    pub(super) fn record_pattern(
        &mut self,
        layout: &[(String, Ty)],
        input: Value,
        fields: &[(String, Pattern)],
        span: Span,
        otherwise: &mut Option<BlockId>,
    ) -> Result<(), LowerError> {
        for (field, pattern) in fields {
            if matches!(pattern, Pattern::Wildcard) {
                continue;
            }
            let (value, ty) = self.project_record_field(layout, input, field, span)?;
            self.payload_pattern(pattern, ty, value, otherwise, span)?;
        }
        Ok(())
    }

    fn project_record_field<'a>(
        &mut self,
        layout: &'a [(String, Ty)],
        handle: Value,
        field: &str,
        span: Span,
    ) -> Result<(Value, &'a Ty), LowerError> {
        let (index, (_, ty)) = layout
            .iter()
            .enumerate()
            .find(|(_, (name, _))| name == field)
            .ok_or_else(|| unsupported(span, "record field has no native storage"))?;
        let value = self.load_record_slot(handle, index, field_tissue(ty, span)?, span)?;
        Ok((value, ty))
    }

    pub(super) fn load_record_slot(
        &mut self,
        handle: Value,
        index: usize,
        tissue: Scalar,
        span: Span,
    ) -> Result<Value, LowerError> {
        Ok(self
            .emit_call(
                Callee::Intrinsic(Intrinsic::RecordGet),
                vec![handle, Value::Int(index_value(index, span)?)],
                Some(tissue),
                span,
            )
            .expect("field lookup has a result"))
    }
}

fn index_value(index: usize, span: Span) -> Result<i64, LowerError> {
    i64::try_from(index).map_err(|_| unsupported(span, "record exceeds native index size"))
}

fn field_tissue(ty: &Ty, span: Span) -> Result<Scalar, LowerError> {
    match ty {
        Ty::Int | Ty::Parameter { .. } => Ok(Scalar::Int),
        Ty::Float => Ok(Scalar::Float),
        Ty::Char => Ok(Scalar::Char),
        Ty::Bool => Ok(Scalar::Bool),
        Ty::Str => Ok(Scalar::Str),
        Ty::Named(..) => Ok(Scalar::Record),
        Ty::Option(_)
        | Ty::Result(..)
        | Ty::Tuple(_)
        | Ty::Vec(_)
        | Ty::Map(..)
        | Ty::Set(_)
        | Ty::Queue(_)
        | Ty::Ref { mutable: false, .. } => payload_tissue(ty, span),
        Ty::Ref { mutable: true, .. } => scalar(ty, span),
        _ => Err(unsupported(
            span,
            format!("record field tissue `{ty}` is outside native MIR"),
        )),
    }
}

pub(super) const fn mutable_field(ty: &Ty) -> bool {
    matches!(ty, Ty::Ref { mutable: true, .. })
}

fn tuple_element_tissue(ty: &Ty, span: Span) -> Result<Scalar, LowerError> {
    if mutable_field(ty) {
        scalar(ty, span)
    } else {
        payload_tissue(ty, span)
    }
}

pub(super) fn tuple_tissue(items: &[Ty], span: Span) -> Result<Scalar, LowerError> {
    for item in items {
        tuple_element_tissue(item, span)?;
    }
    Ok(if items.iter().any(mutable_field) {
        Scalar::LocalRecord
    } else {
        Scalar::Record
    })
}
