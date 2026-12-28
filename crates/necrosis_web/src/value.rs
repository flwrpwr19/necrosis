use std::collections::BTreeMap;
use std::rc::Rc;

use necrosis_diags::Span;
use necrosis_resolve::Target;
use necrosis_syntax::{
    format_fragments, text_template, BinOp, Block, Expr, RiteDecl, Stmt, Type, UnaryOp,
};

use crate::islands::{Integer, Pulse};
use crate::matching::{evaluate_match, is_variant};
use crate::{path, Program, WebError};

#[derive(Clone, PartialEq)]
pub(super) enum Value {
    String(String),
    Int(i64),
    Pulse(Pulse),
    Event(Rc<CapturedRite>),
    ComputedText {
        initial: String,
        text: Option<Rc<crate::strings::Text>>,
        origin: Span,
    },
    Computed {
        initial: Box<Self>,
        integer: Option<Rc<Integer>>,
        labels: Option<[String; 2]>,
        origin: Span,
    },
    Float(f64),
    Bool(bool),
    Color(u32),
    Length(f64),
    Duration(f64),
    Array(Vec<Value>),
    Tuple(Vec<Value>),
    Variant(Target, Vec<Value>),
    Range {
        start: i64,
        end: i64,
        inclusive: bool,
    },
    Record(BTreeMap<String, Value>),
    Token {
        declaration: Span,
        base: Box<Value>,
        varies: bool,
    },
}

#[derive(Clone, Default, PartialEq)]
pub(super) struct Environment {
    pub locals: BTreeMap<String, Value>,
    pub ambient: BTreeMap<String, Value>,
}

#[derive(Clone, PartialEq)]
pub(super) struct CapturedRite {
    pub parameter_count: usize,
    pub body: Block,
    pub scope: Environment,
}

pub(super) fn evaluate(
    program: &Program<'_>,
    expr: &Expr,
    scope: &Environment,
    span: Span,
) -> Result<Value, WebError> {
    let eval = |expr: &Expr| evaluate(program, expr, scope, span);
    let unsupported = || WebError::at(span, "this expression needs runtime evaluation");
    Ok(match expr {
        Expr::Str(text) => Value::String(text.clone()),
        Expr::Char(ch) => Value::String(ch.to_string()),
        Expr::Int(value) => Value::Int(*value),
        Expr::Float(value) if value.is_finite() => Value::Float(*value),
        Expr::Bool(value) => Value::Bool(*value),
        Expr::Color(value) => Value::Color(*value),
        Expr::Length(value, unit) if unit == "px" && value.is_finite() => Value::Length(*value),
        Expr::Duration(value, unit) if unit == "ms" && value.is_finite() => Value::Duration(*value),
        Expr::Ident(_) | Expr::Path(_) => return named(program, expr, scope, span),
        Expr::Field(base, field) => {
            if let Some(token) = expr.design_token_name() {
                let (declaration, token) = program.token(&token, span)?;
                Value::Token {
                    declaration,
                    base: Box::new(evaluate(program, &token.value, scope, declaration)?),
                    varies: token
                        .variants
                        .iter()
                        .any(|variant| variant.value != token.value),
                }
            } else {
                eval(base)?.field(field, span)?.clone()
            }
        }
        Expr::Struct(_, fields) | Expr::Record(fields) => Value::Record(
            fields
                .iter()
                .map(|(key, value)| {
                    let mut value = eval(value)?;
                    if let (Expr::Struct(tissue, _), Value::Pulse(pulse)) = (expr, &mut value) {
                        if pulse.field.is_none() {
                            pulse.field = Some(format!("{tissue}.{key}"));
                        }
                    }
                    Ok((key.clone(), value))
                })
                .collect::<Result<_, WebError>>()?,
        ),
        Expr::Tuple(items) => Value::Tuple(items.iter().map(eval).collect::<Result<_, _>>()?),
        Expr::Array(items) => Value::Array(items.iter().map(eval).collect::<Result<_, _>>()?),
        Expr::Range(start, end, inclusive) => {
            let (Value::Int(start), Value::Int(end)) =
                (eval(start)?.payload(), eval(end)?.payload())
            else {
                return Err(WebError::at(span, "static range bounds must be integers"));
            };
            Value::Range {
                start,
                end,
                inclusive: *inclusive,
            }
        }
        Expr::Index(base, subscript) => index(&eval(base)?, &eval(subscript)?.payload(), span)?,
        Expr::Binary(op, left, right) => {
            let left = eval(left)?.concrete(span)?;
            match (op, &left) {
                (BinOp::And, Value::Bool(false)) | (BinOp::Or, Value::Bool(true)) => left,
                _ => binary(*op, left, eval(right)?.concrete(span)?).ok_or_else(unsupported)?,
            }
        }
        Expr::Unary(UnaryOp::Not, value) => Value::Bool(!eval(value)?.boolean(span)?),
        Expr::Unary(UnaryOp::Neg, value) => match eval(value)?.concrete(span)? {
            Value::Int(int) => Value::Int(int.checked_neg().ok_or_else(unsupported)?),
            Value::Float(float) => Value::Float(-float),
            _ => return Err(unsupported()),
        },
        Expr::Call(callee, args) => return call(program, callee, args, scope, span),
        Expr::Match(node) => return evaluate_match(program, node, scope, span),
        Expr::If(node) => {
            if eval(&node.condition)?.boolean(span)? {
                return block(program, &node.then_block, scope);
            }
            node.else_branch
                .as_deref()
                .map_or_else(|| Err(unsupported()), eval)?
        }
        Expr::Block(node) => return block(program, node, scope),
        Expr::Closure(params, body) => Value::Event(Rc::new(CapturedRite {
            parameter_count: params.len(),
            body: body.clone(),
            scope: scope.clone(),
        })),
        _ => return Err(unsupported()),
    })
}

fn named(
    program: &Program<'_>,
    expr: &Expr,
    scope: &Environment,
    span: Span,
) -> Result<Value, WebError> {
    let name = path(expr).unwrap_or_default();
    if let [name] = name {
        if let Some(value) = scope.locals.get(name) {
            return Ok(value.clone());
        }
    }
    if let Some(variant) = program
        .target(name, span)
        .filter(|target| is_variant(*target))
    {
        return Ok(Value::Variant(variant, Vec::new()));
    }
    Err(WebError::at(
        span,
        format!("static value for `{}` is unavailable", name.join("::")),
    ))
}

fn call(
    program: &Program<'_>,
    callee: &Expr,
    args: &[Expr],
    scope: &Environment,
    span: Span,
) -> Result<Value, WebError> {
    let eval = |expr: &Expr| evaluate(program, expr, scope, span);
    if let (Expr::Ident(name), [Expr::Ident(key)]) = (callee, args) {
        if name == "ambient" {
            return scope
                .ambient
                .get(key)
                .cloned()
                .ok_or_else(|| WebError::at(span, format!("ambient `{key}` has no bound value")));
        }
    }
    match (
        path(callee).and_then(|path| program.target(path, span)),
        args,
    ) {
        (Some(Target::Builtin("format")), args) => format(args, &eval, span),
        (Some(Target::Builtin("pulse")), [arg]) => {
            let value = eval(arg)?.snapshot();
            if let Value::Int(initial) = value {
                let id = program.pulses.get();
                program.pulses.set(id + 1);
                Ok(Value::Pulse(Pulse {
                    id,
                    initial,
                    field: None,
                    mount: program.mount.get(),
                }))
            } else {
                Ok(value)
            }
        }
        (Some(variant), args) if is_variant(variant) => {
            let fields = args.iter().map(eval).collect::<Result<_, _>>()?;
            Ok(Value::Variant(variant, fields))
        }
        (Some(Target::Symbol(id)), args) => {
            let rite = program
                .rite(id)
                .ok_or_else(|| WebError::at(span, "this call needs runtime evaluation"))?;
            invoke(program, rite, args, scope, span)
        }
        _ => Err(WebError::at(span, "this call needs runtime evaluation")),
    }
}

fn invoke(
    program: &Program<'_>,
    rite: &RiteDecl,
    args: &[Expr],
    caller: &Environment,
    span: Span,
) -> Result<Value, WebError> {
    // Limit both active stack frames and total work from recursive helpers.
    const MAX_DEPTH: usize = 64;
    const MAX_CALLS: usize = 25_000;

    let depth = program.call_depth.get();
    if depth >= MAX_DEPTH {
        return Err(WebError::at(span, "static rite call depth limit exceeded"));
    }
    let calls = program.calls.get();
    if calls >= MAX_CALLS {
        return Err(WebError::at(span, "static rite call budget exceeded"));
    }
    program.calls.set(calls + 1);
    let body = rite
        .body
        .as_ref()
        .filter(|_| args.len() == rite.params.len())
        .ok_or_else(|| WebError::at(span, "this rite needs runtime evaluation"))?;
    let locals = rite
        .params
        .iter()
        .zip(args)
        .map(|(param, expr)| Ok((param.name.clone(), evaluate(program, expr, caller, span)?)))
        .collect::<Result<_, WebError>>()?;
    let scope = Environment {
        locals,
        ambient: BTreeMap::new(),
    };
    program.call_depth.set(depth + 1);
    let result = block_body(program, body, &scope, true);
    program.call_depth.set(depth);
    result
}

fn block(program: &Program<'_>, block: &Block, scope: &Environment) -> Result<Value, WebError> {
    block_body(program, block, scope, false)
}

fn block_body(
    program: &Program<'_>,
    block: &Block,
    scope: &Environment,
    allow_return: bool,
) -> Result<Value, WebError> {
    let (statements, result, span) = if let Some(tail) = &block.tail {
        (block.stmts.as_slice(), &tail.node, tail.span)
    } else if let Some((last, statements)) = block.stmts.split_last() {
        if let Stmt::Return(Some(value)) = &last.node {
            if !allow_return {
                return Err(WebError::at(
                    last.span,
                    "an early return needs runtime evaluation",
                ));
            }
            (statements, value, last.span)
        } else {
            return Err(WebError::at(
                last.span,
                "a static block must produce a value",
            ));
        }
    } else {
        return Err(WebError::at(
            block.span,
            "a static block must produce a value",
        ));
    };
    if statements.is_empty() {
        return evaluate(program, result, scope, span);
    }
    let mut scope = scope.clone();
    for stmt in statements {
        let unsupported = || {
            WebError::at(
                stmt.span,
                "static blocks require immutable bindings with initializers",
            )
        };
        let (name, value, span) = match &stmt.node {
            Stmt::Let(decl) if !decl.mutable => (
                &decl.name,
                decl.init.as_ref().ok_or_else(unsupported)?,
                decl.span,
            ),
            Stmt::Fossil(decl) => (&decl.name, &decl.value, decl.span),
            _ => return Err(unsupported()),
        };
        let value = evaluate(program, value, &scope, span)?.snapshot();
        scope.locals.insert(name.clone(), value);
    }
    evaluate(program, result, &scope, span)
}

fn index(base: &Value, subscript: &Value, span: Span) -> Result<Value, WebError> {
    let Value::Array(values) = base else {
        return Err(WebError::at(
            span,
            "static indexing requires an array or slice",
        ));
    };
    let outside = || WebError::at(span, "static index or slice is out of bounds");
    match subscript {
        Value::Int(index) => {
            let index = usize::try_from(*index).map_err(|_| outside())?;
            values.get(index).cloned().ok_or_else(outside)
        }
        Value::Range {
            start,
            end,
            inclusive,
        } => {
            let start = usize::try_from(*start).map_err(|_| outside())?;
            let end = usize::try_from(*end).map_err(|_| outside())?;
            // Validate the order before converting an inclusive end.
            if start > end {
                return Err(outside());
            }
            let end = end
                .checked_add(usize::from(*inclusive))
                .ok_or_else(outside)?;
            let slice = values.get(start..end).ok_or_else(outside)?;
            Ok(Value::Array(slice.to_vec()))
        }
        _ => Err(WebError::at(
            span,
            "static indexing requires an integer or range",
        )),
    }
}

fn format(
    args: &[Expr],
    eval: &impl Fn(&Expr) -> Result<Value, WebError>,
    span: Span,
) -> Result<Value, WebError> {
    let [Expr::Str(template), args @ ..] = args else {
        return Err(WebError::at(
            span,
            "static format requires a string literal",
        ));
    };
    let fragments =
        format_fragments(template, args.len()).map_err(|msg| WebError::at(span, msg))?;
    let mut output = String::new();
    for (index, text) in fragments.into_iter().enumerate() {
        output.push_str(&text);
        if let Some(arg) = args.get(index) {
            output.push_str(&eval(arg)?.display(span)?);
        }
    }
    Ok(Value::String(output))
}

pub(super) fn template_values<'a>(
    template: &str,
    scope: &'a Environment,
    span: Span,
) -> Result<Vec<(String, Option<&'a Value>)>, WebError> {
    let template = text_template(template).map_err(|msg| WebError::at(span, msg))?;
    template
        .literals
        .into_iter()
        .enumerate()
        .map(|(index, text)| {
            let value = if let Some(path) = template.paths.get(index) {
                let mut value = scope.locals.get(path[0]).ok_or_else(|| {
                    WebError::at(
                        span,
                        format!("static value for `{}` is unavailable", path[0]),
                    )
                })?;
                for field in &path[1..] {
                    value = value.field(field, span)?;
                }
                Some(value)
            } else {
                None
            };
            Ok((text, value))
        })
        .collect()
}

impl Value {
    pub(super) fn snapshot(self) -> Self {
        match self {
            Self::Computed { initial, .. } => *initial,
            Self::ComputedText { initial, .. } => Self::String(initial),
            value => value,
        }
    }

    pub(super) fn annotated(self, annotation: Option<&Type>) -> Self {
        if matches!(annotation, Some(Type::Named { path, args }) if path.as_slice() == ["int"] && args.is_empty())
        {
            self.payload()
        } else {
            self
        }
    }

    pub(super) fn payload(self) -> Self {
        match self {
            Self::Pulse(pulse) => Self::Int(pulse.initial),
            value => value.snapshot(),
        }
    }

    pub(super) fn concrete(self, span: Span) -> Result<Self, WebError> {
        match self {
            Self::Token {
                varies: false,
                base,
                ..
            } => Ok(*base),
            Self::Token { varies: true, .. } => Err(WebError::at(
                span,
                "appearance-dependent token values require a CSS style property",
            )),
            value => Ok(value.payload()),
        }
    }

    fn field(&self, field: &str, span: Span) -> Result<&Self, WebError> {
        if let Self::Record(fields) = self {
            if let Some(value) = fields.get(field) {
                return Ok(value);
            }
        }
        Err(WebError::at(
            span,
            format!("static field `{field}` is unavailable"),
        ))
    }

    pub fn boolean(&self, span: Span) -> Result<bool, WebError> {
        match self {
            Self::Bool(value) => Ok(*value),
            Self::Computed { initial, .. } => initial.boolean(span),
            _ => Err(WebError::at(span, "expected a static bool")),
        }
    }

    pub fn display(&self, span: Span) -> Result<String, WebError> {
        Ok(match self {
            Self::String(value) => value.clone(),
            Self::Int(value) => value.to_string(),
            Self::Pulse(pulse) => pulse.initial.to_string(),
            Self::Computed { initial, .. } => return initial.display(span),
            Self::ComputedText { initial, .. } => initial.clone(),
            Self::Float(value) => value.to_string(),
            Self::Bool(value) => value.to_string(),
            Self::Color(value) => format!("#{value:06x}"),
            Self::Length(value) => format!("{value}px"),
            Self::Duration(value) => format!("{value}ms"),
            Self::Token {
                varies: false,
                base,
                ..
            } => return base.display(span),
            Self::Token { varies: true, .. } => {
                return Err(WebError::at(
                    span,
                    "appearance-dependent token values require a CSS style property",
                ))
            }
            Self::Record(_) | Self::Tuple(_) | Self::Variant(..) | Self::Event(_) => {
                return Err(WebError::at(
                    span,
                    "a compound value cannot be rendered as text",
                ))
            }
            Self::Array(_) | Self::Range { .. } => {
                return Err(WebError::at(
                    span,
                    "a collection or range cannot be rendered as text",
                ))
            }
        })
    }
}

fn binary(op: BinOp, left: Value, right: Value) -> Option<Value> {
    use BinOp::{
        Add, And, BitAnd, BitOr, BitXor, Concat, Div, Eq, Ge, Gt, Le, Lt, Mul, Neq, Or, Rem, Shl,
        Shr, Sub,
    };
    match (op, left, right) {
        (Eq, left, right) => Some(Value::Bool(left == right)),
        (Neq, left, right) => Some(Value::Bool(left != right)),
        (And, Value::Bool(left), Value::Bool(right)) => Some(Value::Bool(left && right)),
        (Or, Value::Bool(left), Value::Bool(right)) => Some(Value::Bool(left || right)),
        (Concat, Value::String(mut left), Value::String(right)) => {
            left.push_str(&right);
            Some(Value::String(left))
        }
        (op, Value::Int(left), Value::Int(right)) => Some(match op {
            Add => Value::Int(left.checked_add(right)?),
            Sub => Value::Int(left.checked_sub(right)?),
            Mul => Value::Int(left.checked_mul(right)?),
            Div => Value::Int(left.checked_div(right)?),
            Rem => Value::Int(left.checked_rem(right)?),
            BitAnd => Value::Int(left & right),
            BitOr => Value::Int(left | right),
            BitXor => Value::Int(left ^ right),
            Shl => Value::Int(left << (right & 63)),
            Shr => Value::Int(left >> (right & 63)),
            Lt => Value::Bool(left < right),
            Gt => Value::Bool(left > right),
            Le => Value::Bool(left <= right),
            Ge => Value::Bool(left >= right),
            _ => return None,
        }),
        (op, Value::Length(left), Value::Length(right)) => compare(op, &left, &right),
        (op, Value::Float(left), Value::Float(right)) => {
            let result = match op {
                Add => left + right,
                Sub => left - right,
                Mul => left * right,
                Div => left / right,
                Rem => left % right,
                _ => return compare(op, &left, &right),
            };
            result.is_finite().then_some(Value::Float(result))
        }
        (op, Value::String(left), Value::String(right)) => compare(op, &left, &right),
        _ => None,
    }
}

fn compare<T: PartialOrd>(op: BinOp, left: &T, right: &T) -> Option<Value> {
    Some(Value::Bool(match op {
        BinOp::Lt => left < right,
        BinOp::Gt => left > right,
        BinOp::Le => left <= right,
        BinOp::Ge => left >= right,
        _ => return None,
    }))
}
