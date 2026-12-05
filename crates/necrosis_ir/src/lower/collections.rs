use std::collections::BTreeMap;

use necrosis_diags::Span;
use necrosis_infer::Ty;
use necrosis_syntax::{Expr, ForStmt};

use super::{integer, scalar, unsupported, Builder, LowerError};
use crate::{
    Binary, Callee, InstructionKind, Intrinsic, Scalar, Terminator, Value, VectorOperation,
};

// Rebuilding an array emits MIR for every slot. A declared parameter
// type can name an arbitrarily large array without a matching literal.
const MAX_REBUILT_SLOTS: u64 = 4096;

#[derive(Clone, Copy)]
struct VectorLayout {
    kind: Scalar,
    element: Scalar,
    new: Intrinsic,
    push: Intrinsic,
    get: Intrinsic,
    pop: Intrinsic,
    len: Intrinsic,
    index: Intrinsic,
}

impl VectorLayout {
    fn for_kind(kind: Scalar) -> Option<Self> {
        use Intrinsic as I;
        let (element, new, push, get, pop, len, index) = match kind {
            Scalar::Handle => (
                Scalar::Int,
                I::VecNew,
                I::VecPush,
                I::VecGet,
                I::VecPop,
                I::Len,
                I::Index,
            ),
            Scalar::StrVec => (
                Scalar::Str,
                I::StrVecNew,
                I::StrVecPush,
                I::StrVecGet,
                I::StrVecPop,
                I::StrVecLen,
                I::StrVecIndex,
            ),
            Scalar::Vector(element) => (
                element.tissue(),
                I::TypedVecNew,
                I::TypedVecPush,
                I::TypedVecGet,
                I::TypedVecPop,
                I::TypedVecLen,
                I::TypedVecIndex,
            ),
            _ => return None,
        };
        Some(Self {
            kind,
            element,
            new,
            push,
            get,
            pop,
            len,
            index,
        })
    }

    fn method(self, name: &str, arity: usize) -> Option<(Intrinsic, Option<Scalar>)> {
        match (name, arity) {
            ("push", 1) => Some((self.push, None)),
            ("get", 1) => Some((self.get, Some(Scalar::Option))),
            ("pop", 0) => Some((self.pop, Some(Scalar::Option))),
            ("len" | "is_empty", 0) => Some((self.len, Some(Scalar::Int))),
            _ => None,
        }
    }
}

impl Builder<'_> {
    fn collection(&self, expr: &Expr, span: Span) -> Result<VectorLayout, LowerError> {
        let kind = scalar(&self.native_ty(expr, span)?, span)?;
        VectorLayout::for_kind(kind)
            .ok_or_else(|| unsupported(span, "operation requires a native array, slice, or vector"))
    }

    pub(super) fn vector_constructor(
        &self,
        expr: &Expr,
        span: Span,
    ) -> Result<Intrinsic, LowerError> {
        Ok(self.collection(expr, span)?.new)
    }

    fn collection_value(
        &mut self,
        intrinsic: Intrinsic,
        args: Vec<Value>,
        result: Scalar,
        span: Span,
    ) -> Value {
        self.emit_call(Callee::Intrinsic(intrinsic), args, Some(result), span)
            .expect("collection operation has a result")
    }

    pub(super) fn array(
        &mut self,
        expr: &Expr,
        items: &[Expr],
        span: Span,
    ) -> Result<Value, LowerError> {
        if scalar(&self.native_ty(expr, span)?, span)? == Scalar::LocalRecord {
            let values = items
                .iter()
                .map(|item| self.required(item, span))
                .collect::<Result<Vec<_>, _>>()?;
            return self.pack_record_with_tissue(values, Scalar::LocalRecord, span);
        }
        let layout = self.collection(expr, span)?;
        let array = self.collection_value(layout.new, Vec::new(), layout.kind, span);
        for item in items {
            let item = self.required(item, span)?;
            self.emit_call(
                Callee::Intrinsic(layout.push),
                vec![array, item],
                None,
                span,
            );
        }
        Ok(array)
    }

    pub(super) fn index(
        &mut self,
        base: &Expr,
        index: &Expr,
        span: Span,
    ) -> Result<Value, LowerError> {
        if let Some((owner, element)) = self.vector_owner(base, span)? {
            return self
                .owned_vector_operation(owner, element, VectorOperation::Index, Some(index), span)
                .map(|value| value.expect("index produces an element"));
        }
        if let Ty::Array(item, _) = self.native_ty(base, span)? {
            if super::records::mutable_field(&item) {
                let tissue = scalar(&item, span)?;
                let base = self.required(base, span)?;
                let index = self.required(index, span)?;
                return Ok(self.collection_value(
                    Intrinsic::RecordGet,
                    vec![base, index],
                    tissue,
                    span,
                ));
            }
        }
        let layout = self.collection(base, span)?;
        if !integer(&self.native_ty(index, span)?) {
            return Err(unsupported(span, "native index requires an integer offset"));
        }
        let base = self.required(base, span)?;
        let index = self.required(index, span)?;
        Ok(self.collection_value(layout.index, vec![base, index], layout.element, span))
    }

    pub(super) fn replace_exclusive_array_slot(
        &mut self,
        base: &Expr,
        index: &Expr,
        replacement: Value,
        span: Span,
    ) -> Result<(), LowerError> {
        let (Ty::Array(item, count), Expr::Int(index)) = (self.native_ty(base, span)?, index)
        else {
            return Err(unsupported(
                span,
                "native array assignment requires a fixed slot",
            ));
        };
        if !super::records::mutable_field(&item) {
            return Err(unsupported(
                span,
                "native array assignment requires a mutable reference slot",
            ));
        }
        let slot = u64::try_from(*index)
            .ok()
            .filter(|&index| index < count)
            .ok_or_else(|| unsupported(span, "array index is out of bounds"))?;
        if count > MAX_REBUILT_SLOTS {
            return Err(unsupported(
                span,
                "native reference slot replacement supports up to 4096 array elements",
            ));
        }
        let tissue = scalar(&item, span)?;
        let previous = self.required(base, span)?;
        let count = usize::try_from(count)
            .map_err(|_| unsupported(span, "array exceeds native index size"))?;
        let values = (0..count)
            .map(|index| {
                if index as u64 == slot {
                    Ok(replacement)
                } else {
                    self.load_record_slot(previous, index, tissue, span)
                }
            })
            .collect::<Result<Vec<_>, _>>()?;
        let updated = self.pack_record(values.into_iter(), span)?;
        self.assign_value(base, updated, span)
    }

    pub(super) fn collection_method(
        &mut self,
        receiver: &Expr,
        name: &str,
        args: &[Expr],
        span: Span,
    ) -> Result<Option<Value>, LowerError> {
        if let Some((owner, element)) = self.vector_owner(receiver, span)? {
            let (op, arg) = match (name, args) {
                ("push", [arg]) => (VectorOperation::Push, Some(arg)),
                ("get", [arg]) => (VectorOperation::Get, Some(arg)),
                ("pop", []) => (VectorOperation::Pop, None),
                ("len" | "is_empty", []) => (VectorOperation::Len, None),
                _ => {
                    return Err(unsupported(
                        span,
                        "method is outside native owned vector MIR",
                    ))
                }
            };
            let value = self.owned_vector_operation(owner, element, op, arg, span)?;
            return Ok(if name == "is_empty" {
                value.map(|value| self.binary(Binary::Eq, Scalar::Bool, value, Value::Int(0), span))
            } else {
                value
            });
        }
        let receiver_type = self.native_ty(receiver, span)?;
        let mut ty = &receiver_type;
        if let Ty::Ref { inner, .. } = ty {
            ty = inner;
        }
        let tissue = scalar(ty, span)?;
        let kind = tissue.owned_value().unwrap_or(tissue);
        let signature = collection_method_signature(kind, name, args.len());
        let (operation, result) = signature
            .ok_or_else(|| unsupported(span, "method is outside native collection MIR"))?;
        if let Some((owner, _)) = self
            .owner_receiver(receiver, span)?
            .filter(|(_, ty)| *ty != Scalar::Str)
        {
            let place = self.owner_place(owner, span)?;
            let args = args
                .iter()
                .map(|arg| self.required(arg, span))
                .collect::<Result<_, _>>()?;
            let out = result.map(|ty| self.temp(ty));
            self.emit(
                span,
                InstructionKind::OwnedCollection {
                    out,
                    place,
                    op: operation,
                    args,
                },
            );
            return Ok(self.collection_method_result(name, out.map(Value::Temp), span));
        }
        let receiver = if scalar(&receiver_type, span)? == Scalar::OwnedStr {
            self.read_owned(receiver, span)?
        } else {
            self.required(receiver, span)?
        };
        let mut operands = vec![receiver];
        for arg in args {
            operands.push(self.required(arg, span)?);
        }
        let value = self.emit_call(Callee::Intrinsic(operation), operands, result, span);
        Ok(self.collection_method_result(name, value, span))
    }

    fn collection_method_result(
        &mut self,
        name: &str,
        value: Option<Value>,
        span: Span,
    ) -> Option<Value> {
        if name == "is_empty" {
            value.map(|value| self.binary(Binary::Eq, Scalar::Bool, value, Value::Int(0), span))
        } else {
            value
        }
    }

    pub(super) fn collection_loop(&mut self, node: &ForStmt, span: Span) -> Result<(), LowerError> {
        let layout = self.collection(&node.iterable, span)?;
        let items = self.required(&node.iterable, span)?;
        let end = self.collection_value(layout.len, vec![items], Scalar::Int, span);
        let cursor = self.slot(Scalar::Int);
        self.emit(
            span,
            InstructionKind::Store {
                local: cursor,
                value: Value::Int(0),
            },
        );

        let test = self.block();
        let body = self.block();
        let exit = self.block();
        self.finish(Terminator::Jump(test));

        self.current = Some(test);
        let position = self.load(cursor, span);
        let condition = self.binary(Binary::Lt, Scalar::Bool, position, end, span);
        self.finish(Terminator::Branch {
            condition,
            yes: body,
            no: exit,
        });

        self.current = Some(body);
        self.scopes.push(BTreeMap::new());
        let binding = self.bind(&node.binding, node.body.span)?;
        let item = self.collection_value(layout.index, vec![items, position], layout.element, span);
        self.emit(
            span,
            InstructionKind::Store {
                local: binding,
                value: item,
            },
        );
        self.push_loop(exit, None);
        self.body(&node.body)?;
        self.scopes.pop();
        self.finish_for(cursor, test, span);
        Ok(())
    }
}

fn collection_method_signature(
    kind: Scalar,
    name: &str,
    arity: usize,
) -> Option<(Intrinsic, Option<Scalar>)> {
    if let Some(vector) = VectorLayout::for_kind(kind) {
        vector.method(name, arity)
    } else {
        match (kind, name, arity) {
            (Scalar::Map | Scalar::TypedMap(..), "insert", 2) => Some((Intrinsic::MapInsert, None)),
            (Scalar::Map | Scalar::TypedMap(..), "get", 1) => {
                Some((Intrinsic::MapGet, Some(Scalar::Option)))
            }
            (Scalar::Map | Scalar::TypedMap(..), "len" | "is_empty", 0) => {
                Some((Intrinsic::MapLen, Some(Scalar::Int)))
            }
            (Scalar::Set | Scalar::TypedSet(_), "insert", 1) => {
                Some((Intrinsic::SetInsert, Some(Scalar::Bool)))
            }
            (Scalar::Set | Scalar::TypedSet(_), "contains", 1) => {
                Some((Intrinsic::SetContains, Some(Scalar::Bool)))
            }
            (Scalar::Set | Scalar::TypedSet(_), "len" | "is_empty", 0) => {
                Some((Intrinsic::SetLen, Some(Scalar::Int)))
            }
            (Scalar::Queue | Scalar::TypedQueue(_), "push", 1) => {
                Some((Intrinsic::QueuePush, None))
            }
            (Scalar::Queue | Scalar::TypedQueue(_), "pop", 0) => {
                Some((Intrinsic::QueuePop, Some(Scalar::Option)))
            }
            (Scalar::Queue | Scalar::TypedQueue(_), "peek", 0) => {
                Some((Intrinsic::QueuePeek, Some(Scalar::Option)))
            }
            (Scalar::Queue | Scalar::TypedQueue(_), "len" | "is_empty", 0) => {
                Some((Intrinsic::QueueLen, Some(Scalar::Int)))
            }
            (Scalar::Str, "len" | "is_empty", 0) => Some((Intrinsic::StrLen, Some(Scalar::Int))),
            (Scalar::Str, "uppercase", 0) => Some((Intrinsic::StrUppercase, Some(Scalar::Str))),
            (Scalar::Str, "trim", 0) => Some((Intrinsic::StrTrim, Some(Scalar::Str))),
            (Scalar::Str, "slice", 2) => Some((Intrinsic::StrSlice, Some(Scalar::Option))),
            (Scalar::Str, "parse", 0) => Some((Intrinsic::StrParse, Some(Scalar::Option))),
            (Scalar::Str, "split", 1) => Some((Intrinsic::StrSplit, Some(Scalar::StrVec))),
            _ => None,
        }
    }
}
