use necrosis_diags::Span;
use necrosis_infer::Ty;
use necrosis_resolve::Target;
use necrosis_syntax::{BinOp, Expr, UnaryOp};

use super::{scalar, unsupported, Builder, LowerError};
use crate::{Binary, Callee, InstructionKind, Intrinsic, Terminator, Unary, Value};

impl Builder<'_> {
    /// The value of an expression, or `None` if it is `void` or diverges.
    pub(super) fn expression(
        &mut self,
        expr: &Expr,
        span: Span,
    ) -> Result<Option<Value>, LowerError> {
        let value = self.evaluate(expr, span)?;
        if value.is_some() && matches!(self.native_ty(expr, span), Ok(Ty::Void)) {
            return Ok(None);
        }
        Ok(value)
    }

    fn evaluate(&mut self, expr: &Expr, span: Span) -> Result<Option<Value>, LowerError> {
        let value = match expr {
            Expr::Int(value) => Value::Int(*value),
            Expr::Float(value) => Value::Float(value.to_bits()),
            Expr::Char(value) => Value::Char(*value),
            Expr::Bool(value) => Value::Bool(*value),
            Expr::Str(value) => self.string(value, span),
            Expr::Ident(name) if self.local(name, span).is_ok() => {
                self.load(self.local(name, span)?, span)
            }
            Expr::Ident(name) => return self.exposed_value(std::slice::from_ref(name), span),
            Expr::Path(path) => return self.exposed_value(path, span),
            Expr::Binary(BinOp::Assign, left, right) => {
                return self.assign(left, right, span);
            }
            Expr::Binary(BinOp::Concat, left, right) if self.native_ty(expr, span)? == Ty::Str => {
                let left = self.required(left, span)?;
                let right = self.required(right, span)?;
                self.str_concat(left, right, span)
            }
            Expr::Binary(op @ (BinOp::And | BinOp::Or), left, right) => {
                return self.short_circuit(*op == BinOp::And, left, right, span);
            }
            Expr::Binary(op, left, right) => {
                let op = binary_operator(*op, span)?;
                if matches!(op, Binary::Eq | Binary::Ne)
                    && !matches!(
                        scalar(&self.native_ty(left, span)?, span)?,
                        crate::Scalar::Int
                            | crate::Scalar::Float
                            | crate::Scalar::Char
                            | crate::Scalar::Bool
                            | crate::Scalar::Str
                    )
                {
                    return Err(unsupported(
                        span,
                        "native equality requires int, float, char, bool, or str operands",
                    ));
                }
                let left = self.required(left, span)?;
                let right = self.required(right, span)?;
                self.binary(
                    op,
                    scalar(&self.native_ty(expr, span)?, span)?,
                    left,
                    right,
                    span,
                )
            }
            Expr::Unary(op, operand) => self.unary(*op, operand, expr, span)?,
            Expr::Array(items) => self.array(expr, items, span)?,
            Expr::Tuple(items) => return self.tuple(items, span),
            Expr::Struct(_, fields) => self.record(expr, fields, span)?,
            Expr::Field(base, name) => self.record_field(base, name, span)?,
            Expr::Index(base, index) => self.index(base, index, span)?,
            Expr::Method(receiver, name, args) => {
                if let Some(target) = self.context.inferred.method_target(expr) {
                    return self.native_method(expr, target, receiver, args, span);
                }
                return self.collection_method(receiver, name, args, span);
            }
            Expr::Call(callee, args) => return self.call(expr, callee, args, span),
            Expr::Try(operand) => return self.propagate_variant(expr, operand, span),
            Expr::Match(node) => {
                let result = match self.native_ty(expr, span)? {
                    Ty::Never => None,
                    ty => self.context.optional_scalar(&ty, span)?,
                };
                return self.match_value(node, result, span);
            }
            Expr::Block(block) => return self.body(block),
            Expr::If(node) => {
                let ty = self.native_ty(expr, span)?;
                let result = if ty == Ty::Never {
                    None
                } else {
                    self.context.optional_scalar(&ty, span)?
                };
                return self.conditional(node, span, result);
            }
            Expr::Return(value) => {
                let result = self.expression(value, span)?;
                if self.current.is_some() {
                    self.finish(Terminator::Return(result));
                }
                return Ok(None);
            }
            _ => return Err(unsupported(span, "expression is outside scalar MIR")),
        };
        Ok(Some(value))
    }

    fn unary(
        &mut self,
        op: UnaryOp,
        operand: &Expr,
        expr: &Expr,
        span: Span,
    ) -> Result<Value, LowerError> {
        match op {
            UnaryOp::Neg | UnaryOp::Not => {
                let input = self.required(operand, span)?;
                let out = self.temp(scalar(&self.native_ty(expr, span)?, span)?);
                let op = if op == UnaryOp::Neg {
                    Unary::Neg
                } else {
                    Unary::Not
                };
                self.emit(span, InstructionKind::Unary { out, op, input });
                Ok(Value::Temp(out))
            }
            UnaryOp::RefMut => self.borrow_local(operand, span),
            UnaryOp::Owned => self.own(operand, span),
            UnaryOp::Deref | UnaryOp::Ref => {
                if op == UnaryOp::Ref {
                    scalar(&self.native_ty(expr, span)?, span)?;
                }
                if scalar(&self.native_ty(operand, span)?, span)?
                    .owned_value()
                    .is_some()
                {
                    self.read_owned(operand, span)
                } else if op == UnaryOp::Deref {
                    self.dereference(operand, span)
                } else {
                    self.required(operand, span)
                }
            }
        }
    }

    pub(super) fn required(&mut self, expr: &Expr, span: Span) -> Result<Value, LowerError> {
        self.operand(expr, span)?
            .ok_or_else(|| unsupported(span, "expression does not produce a scalar value"))
    }

    /// The value to store or pass for an expression, or `None` if it diverges.
    pub(super) fn operand(&mut self, expr: &Expr, span: Span) -> Result<Option<Value>, LowerError> {
        match self.expression(expr, span)? {
            None if self.current.is_none() => Ok(None),
            None if self.native_ty(expr, span)? == Ty::Void => Ok(Some(Value::Int(0))),
            None => Err(unsupported(
                span,
                "expression does not produce a scalar value",
            )),
            value => Ok(value),
        }
    }

    fn exposed_value(&mut self, path: &[String], span: Span) -> Result<Option<Value>, LowerError> {
        if let Some(Target::Variant { ordinal, .. }) = self.context.target(path, span) {
            return self.construct_enum(ordinal, &[], span);
        }
        if let Some(Target::Symbol(id)) = self.context.target(path, span) {
            if let Some(fossil) = self.context.fossils.get(&id.0) {
                return self.fossil(&fossil.value, span).map(Some);
            }
        }
        if self.context.target(path, span) == Some(Target::Builtin("None")) {
            return Ok(self.emit_call(
                Callee::Intrinsic(Intrinsic::OptionNone),
                Vec::new(),
                Some(crate::Scalar::Option),
                span,
            ));
        }
        Err(unsupported(span, "value is outside native MIR"))
    }

    pub(super) fn ty(&self, expr: &Expr, span: Span) -> Result<&Ty, LowerError> {
        self.context
            .inferred
            .expression(expr)
            .or_else(|| {
                let Expr::Ident(name) = expr else { return None };
                let local = self.local(name, span).ok()?;
                self.local_types.get(&local.0).copied()
            })
            .ok_or_else(|| unsupported(span, "expression has no inferred type"))
    }

    fn call(
        &mut self,
        expr: &Expr,
        callee: &Expr,
        args: &[Expr],
        span: Span,
    ) -> Result<Option<Value>, LowerError> {
        let path = match callee {
            Expr::Ident(name) if self.local(name, span).is_err() => {
                if let Some(callback) = self.callback(name, span) {
                    let args = args
                        .iter()
                        .map(|arg| self.required(arg, span))
                        .collect::<Result<_, _>>()?;
                    let result = self
                        .context
                        .optional_scalar(&self.native_ty(expr, span)?, span)?;
                    return Ok(self.emit_call(Callee::Rite(callback), args, result, span));
                }
                std::slice::from_ref(name)
            }
            Expr::Path(path) => path,
            _ => return Err(unsupported(span, "indirect calls are outside scalar MIR")),
        };
        let (callee, args) = match self.context.target(path, span) {
            Some(Target::Variant { ordinal, .. }) => {
                return self.construct_enum(ordinal, args, span)
            }
            Some(Target::Symbol(id))
                if matches!(self.context.inferred.symbol(id), Some(Ty::Function(..))) =>
            {
                let (instance, args) =
                    self.specialize_call(id, args, &self.native_ty(expr, span)?, span)?;
                (Callee::Rite(instance), args)
            }
            Some(Target::Builtin(name)) => {
                let intrinsic = match name {
                    "println" => Intrinsic::Println,
                    "panic" => return self.panic(args, span),
                    "format" => return self.format(args, span),
                    "eprintln" => Intrinsic::Eprintln,
                    "print" => Intrinsic::Print,
                    "Err" => Intrinsic::ResultErr,
                    "Ok" => return self.wrap_variant(Intrinsic::ResultOk, args, span),
                    "read_to_string" => Intrinsic::ReadToString,
                    "read_line" => Intrinsic::ReadLine,
                    "read_all" => Intrinsic::ReadAll,
                    "args" => Intrinsic::Args,
                    "display" => Intrinsic::Display,
                    "from_bytes" => Intrinsic::StrFromBytes,
                    "write" => Intrinsic::Write,
                    "write_bytes" => Intrinsic::WriteBytes,
                    "read_bytes" => Intrinsic::ReadBytes,
                    "assert_eq" => Intrinsic::AssertEq,
                    "Vec::new" => self.vector_constructor(expr, span)?,
                    "Map::new" => Intrinsic::MapNew,
                    "Set::new" => Intrinsic::SetNew,
                    "Queue::new" => Intrinsic::QueueNew,
                    "Some" => return self.wrap_variant(Intrinsic::OptionSome, args, span),
                    _ => return Err(unsupported(span, "callee is outside native MIR")),
                };
                (Callee::Intrinsic(intrinsic), args.iter().collect())
            }
            _ => return Err(unsupported(span, "callee is outside scalar MIR")),
        };
        let mut args: Vec<Value> = args
            .into_iter()
            .map(|arg| {
                let Callee::Intrinsic(
                    intrinsic @ (Intrinsic::Println
                    | Intrinsic::Eprintln
                    | Intrinsic::Print
                    | Intrinsic::Display),
                ) = callee
                else {
                    return self.required(arg, span);
                };
                let ty = self.native_ty(arg, span)?;
                if ty == Ty::Void {
                    return Err(unsupported(span, "`void` has no text form"));
                }
                let tissue = scalar(&ty, span)?;
                if tissue == crate::Scalar::OwnedStr {
                    return self.read_owned(arg, span);
                }
                let value = self.required(arg, span)?;
                // Only `println` has a form for each displayable tissue.
                if matches!(intrinsic, Intrinsic::Eprintln | Intrinsic::Print)
                    && tissue != crate::Scalar::Str
                {
                    return Ok(self.result_intrinsic(
                        Intrinsic::Display,
                        vec![value],
                        crate::Scalar::Str,
                        span,
                    ));
                }
                Ok(value)
            })
            .collect::<Result<_, _>>()?;
        // The runtime appends to the vector itself, so it gets what the reference names.
        if matches!(callee, Callee::Intrinsic(Intrinsic::ReadBytes)) {
            args[1] = self.named_vector(args[1], span);
        }
        let result = self
            .context
            .optional_scalar(&self.native_ty(expr, span)?, span)?;
        Ok(self.emit_call(callee, args, result, span))
    }

    fn named_vector(&mut self, reference: Value, span: Span) -> Value {
        let out = self.temp(crate::Scalar::Handle);
        self.emit(span, InstructionKind::LoadRef { out, reference });
        Value::Temp(out)
    }

    pub(super) fn emit_call(
        &mut self,
        callee: Callee,
        args: Vec<Value>,
        result: Option<crate::Scalar>,
        span: Span,
    ) -> Option<Value> {
        let out = result.map(|ty| self.temp(ty));
        self.emit(span, InstructionKind::Call { out, callee, args });
        out.map(Value::Temp)
    }
}

fn binary_operator(op: BinOp, span: Span) -> Result<Binary, LowerError> {
    Ok(match op {
        BinOp::Add => Binary::Add,
        BinOp::Sub => Binary::Sub,
        BinOp::Mul => Binary::Mul,
        BinOp::Eq => Binary::Eq,
        BinOp::Neq => Binary::Ne,
        BinOp::Lt => Binary::Lt,
        BinOp::Le => Binary::Le,
        BinOp::Gt => Binary::Gt,
        BinOp::Ge => Binary::Ge,
        BinOp::Rem => Binary::Rem,
        BinOp::Div => Binary::Div,
        BinOp::BitAnd => Binary::BitAnd,
        BinOp::BitOr => Binary::BitOr,
        BinOp::BitXor => Binary::BitXor,
        BinOp::Shl => Binary::Shl,
        BinOp::Shr => Binary::Shr,
        BinOp::And | BinOp::Or => unreachable!("logical operators are handled as branches"),
        BinOp::Concat => return Err(unsupported(span, "concatenation is outside scalar MIR")),
        BinOp::Assign => unreachable!("assignment is handled as a store"),
    })
}
