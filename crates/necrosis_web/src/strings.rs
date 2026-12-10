//! Runtime text expressions with numeric leaves evaluated by Wasm.

use std::fmt::Write;
use std::rc::Rc;

use necrosis_diags::Span;
use necrosis_resolve::Target;
use necrosis_syntax::{format_fragments, BinOp, Expr};

use crate::islands::{self, Integer};
use crate::value::{evaluate, Environment, Value};
use crate::{path, Program};

#[derive(Clone, PartialEq)]
pub(super) enum Text {
    Literal(String),
    Scalar(Rc<Integer>, bool),
    Join(Vec<Rc<Self>>),
    Select(Rc<Integer>, Rc<Self>, Rc<Self>),
}

pub(super) fn lower(
    program: &Program<'_>,
    scope: &Environment,
    span: Span,
    expr: &Expr,
) -> Option<Rc<Text>> {
    let recurse = |expr| lower(program, scope, span, expr);
    match expr {
        Expr::Str(value) => Some(Rc::new(Text::Literal(value.clone()))),
        Expr::Binary(BinOp::Concat, left, right) => {
            Some(Rc::new(Text::Join(vec![recurse(left)?, recurse(right)?])))
        }
        Expr::If(choice) if choice.then_block.stmts.is_empty() => {
            let condition = islands::integer(program, scope, span, &choice.condition)?;
            let selected = choice.then_block.tail.as_ref()?;
            Some(Rc::new(Text::Select(
                condition,
                lower(program, scope, selected.span, &selected.node)?,
                recurse(choice.else_branch.as_deref()?)?,
            )))
        }
        Expr::Block(block) if block.stmts.is_empty() => {
            let tail = block.tail.as_ref()?;
            lower(program, scope, tail.span, &tail.node)
        }
        Expr::Call(callee, args)
            if path(callee).and_then(|name| program.target(name, span))
                == Some(Target::Builtin("format")) =>
        {
            let [Expr::Str(template), args @ ..] = args.as_slice() else {
                return None;
            };
            let fragments = format_fragments(template, args.len()).ok()?;
            let mut parts = Vec::new();
            for (index, fragment) in fragments.into_iter().enumerate() {
                parts.push(Rc::new(Text::Literal(fragment)));
                if let Some(arg) = args.get(index) {
                    parts.push(display(program, scope, span, arg)?);
                }
            }
            Some(Rc::new(Text::Join(parts)))
        }
        _ if islands::stable_place(expr) => {
            match evaluate(program, expr, scope, span).ok()? {
                Value::ComputedText { text, .. } => text,
                Value::Computed {
                    integer: Some(condition),
                    labels: Some([no, yes]),
                    initial,
                    ..
                } if matches!(*initial, Value::String(_)) => Some(Rc::new(Text::Select(
                    condition,
                    Rc::new(Text::Literal(yes)),
                    Rc::new(Text::Literal(no)),
                ))),
                // A literal from an ordinary vessel remains a snapshot.
                Value::String(value) => Some(Rc::new(Text::Literal(value))),
                _ => None,
            }
        }
        _ => None,
    }
}

fn display(
    program: &Program<'_>,
    scope: &Environment,
    span: Span,
    expr: &Expr,
) -> Option<Rc<Text>> {
    let value = evaluate(program, expr, scope, span).ok()?.payload();
    match value {
        Value::Int(_) | Value::Bool(_) => Some(Rc::new(Text::Scalar(
            islands::integer(program, scope, span, expr)?,
            matches!(value, Value::Bool(_)),
        ))),
        Value::String(_) => lower(program, scope, span, expr),
        _ => None,
    }
}

impl Text {
    pub fn encode(&self, program: &Program<'_>) -> Option<String> {
        let mut encoded = String::new();
        self.emit(program, &mut encoded, 0)?;
        (encoded.len() <= 12_000).then_some(encoded)
    }

    fn emit(&self, program: &Program<'_>, out: &mut String, depth: usize) -> Option<()> {
        if depth >= 128 || out.len() > 12_000 {
            return None;
        }
        match self {
            Self::Literal(text) => json_string(out, text),
            Self::Scalar(integer, boolean) => {
                out.push_str(if *boolean { "[1," } else { "[0," });
                emit_function(program, integer, out)?;
                out.push(']');
            }
            Self::Join(parts) => {
                out.push_str("[2");
                for part in parts {
                    out.push(',');
                    part.emit(program, out, depth + 1)?;
                }
                out.push(']');
            }
            Self::Select(condition, yes, no) => {
                out.push_str("[3,");
                emit_function(program, condition, out)?;
                out.push(',');
                yes.emit(program, out, depth + 1)?;
                out.push(',');
                no.emit(program, out, depth + 1)?;
                out.push(']');
            }
        }
        Some(())
    }
}

fn emit_function(program: &Program<'_>, integer: &Integer, out: &mut String) -> Option<()> {
    let (module, inputs) = islands::function(program, integer)?.encode();
    json_string(out, &module);
    out.push(',');
    json_string(out, &inputs);
    Some(())
}

fn json_string(out: &mut String, text: &str) {
    out.push('"');
    for ch in text.chars() {
        match ch {
            '"' | '\\' => {
                out.push('\\');
                out.push(ch);
            }
            '\0'..='\u{1f}' => {
                let _ = write!(out, "\\u{:04x}", u32::from(ch));
            }
            _ => out.push(ch),
        }
    }
    out.push('"');
}
