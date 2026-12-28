use std::{
    collections::{BTreeMap, HashMap},
    sync::Arc,
};

use necrosis_react::PulseId;
use necrosis_syntax::{text_template, BinOp, Block, Expr, IfExpr, Stmt, UnaryOp};

use super::{Failure, PulseValue};

pub(super) type Values = BTreeMap<PulseId, PulseValue>;
pub(super) type Paths = HashMap<String, PulseId>;
pub(super) type Constants = HashMap<String, PulseValue>;
pub(super) type Derived = HashMap<String, Arc<ValueExpr>>;

#[derive(Clone, Copy)]
pub(super) struct Environment<'a> {
    pub paths: &'a Paths,
    pub constants: &'a Constants,
    pub derived: &'a Derived,
}

impl Environment<'_> {
    fn read(self, name: &str) -> Result<ValueExpr, Failure> {
        if let Some(value) = self.derived.get(name) {
            Ok(ValueExpr::Derived(Arc::clone(value)))
        } else if let Some(&cell) = self.paths.get(name) {
            Ok(ValueExpr::Pulse(cell))
        } else if let Some(value) = self.constants.get(name) {
            Ok(ValueExpr::Literal(value.clone()))
        } else {
            Err(format!("unbound native value {name}").into())
        }
    }

    pub fn constant(self, expr: &Expr) -> Option<PulseValue> {
        match expr {
            Expr::Int(value) => Some(PulseValue::Int(*value)),
            Expr::Bool(value) => Some(PulseValue::Bool(*value)),
            Expr::Str(value) => Some(PulseValue::Text(value.clone())),
            Expr::Ident(name) if !self.derived.contains_key(name) => {
                self.constants.get(name).cloned()
            }
            _ => None,
        }
    }
}

pub(super) enum ValueExpr {
    Literal(PulseValue),
    Pulse(PulseId),
    Derived(Arc<Self>),
    Argument,
    Binary(BinOp, Box<Self>, Box<Self>),
    Unary(UnaryOp, Box<Self>),
}

impl ValueExpr {
    pub fn compile(
        expr: &Expr,
        env: Environment<'_>,
        argument: Option<&str>,
    ) -> Result<Self, Failure> {
        Ok(match expr {
            Expr::Int(value) => Self::Literal(PulseValue::Int(*value)),
            Expr::Bool(value) => Self::Literal(PulseValue::Bool(*value)),
            Expr::Str(value) => Self::Literal(PulseValue::Text(value.clone())),
            Expr::Ident(name) if Some(name.as_str()) == argument => Self::Argument,
            Expr::Ident(_) | Expr::Field(..) => {
                env.read(&field_path(expr).ok_or("expected a concrete native value path")?)?
            }
            Expr::Binary(op, left, right) if *op != BinOp::Assign => Self::Binary(
                *op,
                Box::new(Self::compile(left, env, argument)?),
                Box::new(Self::compile(right, env, argument)?),
            ),
            Expr::Unary(op @ (UnaryOp::Neg | UnaryOp::Not), value) => {
                Self::Unary(*op, Box::new(Self::compile(value, env, argument)?))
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
            Self::Derived(value) => value.evaluate(values, staged, argument),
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
        (BinOp::BitAnd, Int(left), Int(right)) => Ok(Int(left & right)),
        (BinOp::BitOr, Int(left), Int(right)) => Ok(Int(left | right)),
        (BinOp::BitXor, Int(left), Int(right)) => Ok(Int(left ^ right)),
        (BinOp::Shl, Int(left), Int(right)) => Ok(Int(left << (right & 63))),
        (BinOp::Shr, Int(left), Int(right)) => Ok(Int(left >> (right & 63))),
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

pub(super) fn field_path(expr: &Expr) -> Option<String> {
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
    Template(Vec<String>, Vec<ValueExpr>),
}

impl TextBinding {
    pub fn compile(expr: &Expr, env: Environment<'_>, interpolate: bool) -> Result<Self, Failure> {
        if let (Expr::Str(text), true) = (expr, interpolate) {
            let template = text_template(text)?;
            let bindings = template
                .paths
                .iter()
                .map(|path| env.read(&path.join(".")))
                .collect::<Result<Vec<_>, _>>()?;
            Ok(Self::Template(template.literals, bindings))
        } else {
            Ok(Self::Value(ValueExpr::compile(expr, env, None)?))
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
        let staged = BTreeMap::new();
        match self {
            Self::Value(value) => Ok(text(&value.evaluate(values, &staged, None)?)),
            Self::Template(literals, bindings) => {
                let mut result = String::new();
                for (literal, binding) in literals.iter().zip(bindings) {
                    result.push_str(literal);
                    result.push_str(&text(&binding.evaluate(values, &staged, None)?));
                }
                if let Some(tail) = literals.last() {
                    result.push_str(tail);
                }
                Ok(result)
            }
        }
    }
}

pub(super) struct Callback(Vec<Instruction>);

enum Instruction {
    Write(PulseId, ValueExpr),
    Branch(ValueExpr, Vec<Self>, Vec<Self>),
    Return,
}

impl Callback {
    pub fn compile(expr: &Expr, env: Environment<'_>, input: bool) -> Result<Self, Failure> {
        let Expr::Closure(params, block) = expr else {
            return Err("native callback must be a closure".into());
        };
        if params.len() != usize::from(input) {
            return Err("native callback has unsupported parameters".into());
        }
        let argument = params.first().map(|param| param.name.as_str());
        Ok(Self(Instruction::block(block, env, argument)?))
    }

    pub fn evaluate(
        &self,
        values: &Values,
        argument: Option<&PulseValue>,
    ) -> Result<Values, Failure> {
        let mut staged = BTreeMap::new();
        Instruction::run(&self.0, values, &mut staged, argument)?;
        Ok(staged)
    }
}

impl Instruction {
    fn block(
        block: &Block,
        env: Environment<'_>,
        argument: Option<&str>,
    ) -> Result<Vec<Self>, Failure> {
        let mut instructions = block
            .stmts
            .iter()
            .map(|statement| match &statement.node {
                Stmt::Expr(Expr::Binary(BinOp::Assign, left, right)) => Ok(Self::Write(
                    cell(left, env.paths)?,
                    ValueExpr::compile(right, env, argument)?,
                )),
                Stmt::If(branch) | Stmt::Expr(Expr::If(branch)) => {
                    Self::branch(branch, env, argument)
                }
                Stmt::Return(None) => Ok(Self::Return),
                _ => Err(
                    "native callbacks support assignments, conditionals, and early void returns"
                        .into(),
                ),
            })
            .collect::<Result<Vec<_>, Failure>>()?;
        match block.tail.as_deref().map(|tail| &tail.node) {
            Some(Expr::Binary(BinOp::Assign, left, right)) => instructions.push(Self::Write(
                cell(left, env.paths)?,
                ValueExpr::compile(right, env, argument)?,
            )),
            Some(Expr::If(branch)) => instructions.push(Self::branch(branch, env, argument)?),
            Some(_) => return Err("native callback blocks must return void".into()),
            None => {}
        }
        Ok(instructions)
    }

    fn branch(
        branch: &IfExpr,
        env: Environment<'_>,
        argument: Option<&str>,
    ) -> Result<Self, Failure> {
        let otherwise = match branch.else_branch.as_deref() {
            None => Vec::new(),
            Some(Expr::Block(block)) => Self::block(block, env, argument)?,
            Some(Expr::If(branch)) => vec![Self::branch(branch, env, argument)?],
            _ => return Err("unsupported native callback else branch".into()),
        };
        Ok(Self::Branch(
            ValueExpr::compile(&branch.condition, env, argument)?,
            Self::block(&branch.then_block, env, argument)?,
            otherwise,
        ))
    }

    /// Returns true when an explicit return should exit the entire callback.
    fn run(
        code: &[Self],
        values: &Values,
        staged: &mut Values,
        argument: Option<&PulseValue>,
    ) -> Result<bool, Failure> {
        for instruction in code {
            match instruction {
                Self::Write(id, expr) => {
                    let value = expr.evaluate(values, staged, argument)?;
                    staged.insert(*id, value);
                }
                Self::Branch(condition, yes, no) => {
                    let PulseValue::Bool(condition) =
                        condition.evaluate(values, staged, argument)?
                    else {
                        return Err("native callback condition must be boolean".into());
                    };
                    if Self::run(if condition { yes } else { no }, values, staged, argument)? {
                        return Ok(true);
                    }
                }
                Self::Return => return Ok(true),
            }
        }
        Ok(false)
    }
}
