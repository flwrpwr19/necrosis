//! Direct native calls to statically selected method bodies.

use necrosis_diags::Span;
use necrosis_infer::Ty;
use necrosis_syntax::{Expr, ForStmt};

use super::{site, specializations::collect_generics, unsupported, Builder, LowerError};
use crate::{Callee, InstructionKind, Intrinsic, Scalar, Terminator, Value};

impl Builder<'_> {
    pub(super) fn iterator_loop(
        &mut self,
        node: &ForStmt,
        target: Span,
        span: Span,
    ) -> Result<(), LowerError> {
        let source = self
            .context
            .methods
            .get(&site(target))
            .copied()
            .ok_or_else(|| unsupported(span, "iterator method needs a native witness"))?;
        let receiver = self.native_ty(&node.iterable, span)?;
        let native = self.method_instance(source, &receiver, &[], span)?;
        self.owned_scopes.push(Vec::new());
        let iterable = self.required(&node.iterable, span)?;
        let place = self.slot(Scalar::Record);
        self.emit(
            span,
            InstructionKind::Store {
                local: place,
                value: iterable,
            },
        );
        let reference = self.temp(Scalar::MutRecordRef);
        self.emit(
            span,
            InstructionKind::BorrowLocal {
                out: reference,
                local: place,
            },
        );
        let test = self.block();
        self.finish(Terminator::Jump(test));
        self.current = Some(test);
        let item = self
            .emit_call(
                Callee::Rite(native),
                vec![Value::Temp(reference)],
                Some(Scalar::Option),
                span,
            )
            .expect("iterator returns an option");
        let (body, exit) = self.branch_variant(Intrinsic::OptionIsSome, item, span);
        self.current = Some(body);
        self.scopes.push(std::collections::BTreeMap::new());
        let binding = self.bind(&node.binding, node.body.span)?;
        let item = self.result_intrinsic(
            Intrinsic::OptionPayload,
            vec![item],
            self.locals[binding.0],
            span,
        );
        self.emit(
            span,
            InstructionKind::Store {
                local: binding,
                value: item,
            },
        );
        self.push_loop(exit, Some(test));
        self.body(&node.body)?;
        self.scopes.pop();
        self.loops.pop();
        if self.current.is_some() {
            self.finish(Terminator::Jump(test));
        }
        self.current = Some(exit);
        self.exit_owner_scope(None, span);
        Ok(())
    }

    pub(super) fn native_method(
        &mut self,
        expression: &Expr,
        target: Span,
        receiver: &Expr,
        arguments: &[Expr],
        span: Span,
    ) -> Result<Option<Value>, LowerError> {
        let actual_receiver = self.native_ty(receiver, span)?;
        let target = if let Some((graft, arguments)) = self.context.inferred.graft_call(expression)
        {
            let Expr::Method(_, name, _) = expression else {
                unreachable!()
            };
            let file = self.witness_file.unwrap_or(span.file);
            let arguments: Vec<_> = arguments
                .iter()
                .map(|argument| self.context.apply_types(argument, &self.types, file))
                .collect();
            self.context
                .inferred
                .graft_witness_method(
                    graft,
                    receiver_tissue(&actual_receiver),
                    &arguments,
                    file,
                    name,
                )
                .ok_or_else(|| {
                    unsupported(span, "native graft method needs a unique concrete witness")
                })?
        } else {
            target
        };
        let source = self
            .context
            .methods
            .get(&site(target))
            .copied()
            .ok_or_else(|| unsupported(span, "native graft method needs a concrete witness"))?;
        let native = self.method_instance(source, &actual_receiver, arguments, span)?;
        let (parameters, _) = self.context.signature(source, span)?;
        let expected = parameters
            .first()
            .ok_or_else(|| unsupported(span, "method has no receiver"))?;
        let result = self
            .context
            .optional_scalar(&self.native_ty(expression, span)?, span)?;
        let receiver = match expected {
            Ty::Ref { mutable: true, .. }
                if !matches!(actual_receiver, Ty::Ref { mutable: true, .. }) =>
            {
                self.borrow_local(receiver, span)?
            }
            Ty::Ref { mutable: false, .. } => self.dereference(receiver, span)?,
            _ => self.required(receiver, span)?,
        };
        let args = std::iter::once(Ok(receiver))
            .chain(
                arguments
                    .iter()
                    .map(|argument| self.required(argument, span)),
            )
            .collect::<Result<_, _>>()?;
        Ok(self.emit_call(Callee::Rite(native), args, result, span))
    }

    fn method_instance(
        &self,
        source: necrosis_resolve::SymbolId,
        receiver: &Ty,
        arguments: &[Expr],
        span: Span,
    ) -> Result<necrosis_resolve::SymbolId, LowerError> {
        let (parameters, _) = self.context.signature(source, span)?;
        let (self_type, parameters) = parameters
            .split_first()
            .ok_or_else(|| unsupported(span, "method has no receiver"))?;
        let mut types = super::specializations::Substitution::new();
        collect_generics(
            receiver_tissue(self_type),
            receiver_tissue(receiver),
            &mut types,
        );
        for (parameter, argument) in parameters.iter().zip(arguments) {
            collect_generics(parameter, &self.native_ty(argument, span)?, &mut types);
        }
        let file = (!types.is_empty()).then_some(self.witness_file.unwrap_or(span.file));
        Ok(self
            .context
            .specializations
            .request_typed(source, Vec::new(), types, file))
    }
}

fn receiver_tissue(mut ty: &Ty) -> &Ty {
    while let Ty::Ref { inner, .. } | Ty::Owned(inner) = ty {
        ty = inner;
    }
    ty
}
