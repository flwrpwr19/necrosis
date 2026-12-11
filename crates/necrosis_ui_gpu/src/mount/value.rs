use std::collections::{BTreeMap, HashMap};

use necrosis_react::PulseId;
use necrosis_syntax::{text_template, BinOp, Expr, Stmt, UnaryOp};

use super::{Failure, PulseValue};

type Values = BTreeMap<PulseId, PulseValue>;
type Paths = HashMap<String, PulseId>;

pub(super) enum ValueExpr {
    Literal(PulseValue),
    Pulse(PulseId),
    Argument,
    Binary(BinOp, Box<Self>, Box<Self>),
    Unary(UnaryOp, Box<Self>),
}

impl ValueExpr {
    pub fn compile(expr: &Expr, paths: &Paths, argument: Option<&str>) -> Result<Self, Failure> {
        Ok(match expr {
            Expr::Int(value) => Self::Literal(PulseValue::Int(*value)),
            Expr::Bool(value) => Self::Literal(PulseValue::Bool(*value)),
            Expr::Str(value) => Self::Literal(PulseValue::Text(value.clone())),
            Expr::Ident(name) if Some(name.as_str()) == argument => Self::Argument,
            Expr::Ident(_) | Expr::Field(..) => Self::Pulse(cell(expr, paths)?),
            Expr::Binary(op, left, right) if *op != BinOp::Assign => Self::Binary(
                *op,
                Box::new(Self::compile(left, paths, argument)?),
                Box::new(Self::compile(right, paths, argument)?),
            ),
            Expr::Unary(op @ (UnaryOp::Neg | UnaryOp::Not), value) => {
                Self::Unary(*op, Box::new(Self::compile(value, paths, argument)?))
            }
            _ => return Err(format!("unsupported native value expression {expr:?}").into()),
        })
    }

    pub fn evaluate(
        &self,
        values: &Values,
        staged: &Values,
        argument: Option<&PulseValue>,
    ) -> Result<PulseValue, Failure> {
        match self {
            Self::Literal(value) => Ok(value.clone()),
            Self::Pulse(id) => staged
                .get(id)
                .or_else(|| values.get(id))
                .cloned()
                .ok_or_else(|| "unbound native pulse".into()),
            Self::Argument => argument
                .cloned()
                .ok_or_else(|| "missing callback argument".into()),
            Self::Unary(op, value) => match (op, value.evaluate(values, staged, argument)?) {
                (UnaryOp::Not, PulseValue::Bool(value)) => Ok(PulseValue::Bool(!value)),
                (UnaryOp::Neg, PulseValue::Int(value)) => numeric(value.checked_neg()),
                _ => Err("native unary operand has the wrong type".into()),
            },
            Self::Binary(op, left, right) => {
                let left = left.evaluate(values, staged, argument)?;
                if matches!(
                    (op, &left),
                    (BinOp::And, PulseValue::Bool(false)) | (BinOp::Or, PulseValue::Bool(true))
                ) {
                    return Ok(left);
                }
                binary(*op, left, right.evaluate(values, staged, argument)?)
            }
        }
    }
}

fn numeric(value: Option<i64>) -> Result<PulseValue, Failure> {
    value
        .map(PulseValue::Int)
        .ok_or_else(|| "native integer arithmetic overflow or division by zero".into())
}

fn binary(op: BinOp, left: PulseValue, right: PulseValue) -> Result<PulseValue, Failure> {
    use PulseValue::{Bool, Int, Text};
    match (op, left, right) {
        (BinOp::Add, Int(left), Int(right)) => numeric(left.checked_add(right)),
        (BinOp::Sub, Int(left), Int(right)) => numeric(left.checked_sub(right)),
        (BinOp::Mul, Int(left), Int(right)) => numeric(left.checked_mul(right)),
        (BinOp::Div, Int(left), Int(right)) => numeric(left.checked_div(right)),
        (BinOp::Rem, Int(left), Int(right)) => numeric(left.checked_rem(right)),
        (BinOp::Lt, Int(left), Int(right)) => Ok(Bool(left < right)),
        (BinOp::Gt, Int(left), Int(right)) => Ok(Bool(left > right)),
        (BinOp::Le, Int(left), Int(right)) => Ok(Bool(left <= right)),
        (BinOp::Ge, Int(left), Int(right)) => Ok(Bool(left >= right)),
        (BinOp::Eq, left, right) => Ok(Bool(left == right)),
        (BinOp::Neq, left, right) => Ok(Bool(left != right)),
        (BinOp::And, Bool(left), Bool(right)) => Ok(Bool(left && right)),
        (BinOp::Or, Bool(left), Bool(right)) => Ok(Bool(left || right)),
        (BinOp::Concat, Text(left), Text(right)) => Ok(Text(left + &right)),
        _ => Err("unsupported native binary operands".into()),
    }
}

fn field_path(expr: &Expr) -> Option<String> {
    match expr {
        Expr::Ident(name) => Some(name.clone()),
        Expr::Field(base, name) => Some(format!("{}.{name}", field_path(base)?)),
        _ => None,
    }
}

fn cell(expr: &Expr, paths: &Paths) -> Result<PulseId, Failure> {
    let path = field_path(expr).ok_or("expected a concrete native pulse path")?;
    paths
        .get(&path)
        .copied()
        .ok_or_else(|| format!("unbound native pulse {path}").into())
}

pub(super) enum TextBinding {
    Value(ValueExpr),
    Template(Vec<String>, Vec<PulseId>),
}

impl TextBinding {
    pub fn compile(expr: &Expr, paths: &Paths, interpolate: bool) -> Result<Self, Failure> {
        if let (Expr::Str(text), true) = (expr, interpolate) {
            let template = text_template(text)?;
            let bindings = template
                .paths
                .iter()
                .map(|path| {
                    let name = path.join(".");
                    paths
                        .get(&name)
                        .copied()
                        .ok_or_else(|| format!("unbound native pulse {name}"))
                })
                .collect::<Result<Vec<_>, _>>()?;
            Ok(Self::Template(template.literals, bindings))
        } else {
            Ok(Self::Value(ValueExpr::compile(expr, paths, None)?))
        }
    }

    pub fn evaluate(&self, values: &Values) -> Result<String, Failure> {
        fn text(value: &PulseValue) -> String {
            match value {
                PulseValue::Text(text) => text.clone(),
                PulseValue::Int(value) => value.to_string(),
                PulseValue::Bool(value) => value.to_string(),
            }
        }
        match self {
            Self::Value(value) => Ok(text(&value.evaluate(values, &BTreeMap::new(), None)?)),
            Self::Template(literals, bindings) => {
                let mut result = String::new();
                for (literal, cell) in literals.iter().zip(bindings) {
                    result.push_str(literal);
                    result.push_str(&text(&values[cell]));
                }
                if let Some(tail) = literals.last() {
                    result.push_str(tail);
                }
                Ok(result)
            }
        }
    }
}

pub(super) struct Callback(Vec<(PulseId, ValueExpr)>);

impl Callback {
    pub fn compile(expr: &Expr, paths: &Paths, input: bool) -> Result<Self, Failure> {
        let Expr::Closure(params, block) = expr else {
            return Err("native callback must be a closure".into());
        };
        if params.len() != usize::from(input) || block.tail.is_some() {
            return Err("native callback has unsupported parameters or return value".into());
        }
        let argument = params.first().map(|param| param.name.as_str());
        let assignments = block
            .stmts
            .iter()
            .map(|statement| {
                let Stmt::Expr(Expr::Binary(BinOp::Assign, left, right)) = &statement.node else {
                    return Err("native callbacks currently accept pulse assignments".into());
                };
                Ok((
                    cell(left, paths)?,
                    ValueExpr::compile(right, paths, argument)?,
                ))
            })
            .collect::<Result<_, Failure>>()?;
        Ok(Self(assignments))
    }

    pub fn evaluate(
        &self,
        values: &Values,
        argument: Option<&PulseValue>,
    ) -> Result<Values, Failure> {
        let mut staged = BTreeMap::new();
        for (id, expr) in &self.0 {
            let value = expr.evaluate(values, &staged, argument)?;
            staged.insert(*id, value);
        }
        Ok(staged)
    }
}
