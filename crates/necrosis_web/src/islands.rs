//! Lower integer pulse button handlers to small, independent Wasm modules.

use std::cell::Cell;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use necrosis_diags::Span;
use necrosis_resolve::Target;
use necrosis_syntax::{BinOp, Block, Expr, IfExpr, Stmt, Type, UnaryOp, VesselDecl, WhileStmt};

use crate::value::{evaluate, Environment, Value};
use crate::{path, Program, WebError};

pub(super) const BOOT: &str = concat!(include_str!("motion.js"), include_str!("islands.js"));

#[derive(Clone, PartialEq)]
pub(super) struct Pulse {
    pub id: usize,
    pub initial: i64,
    pub field: Option<String>,
    pub mount: u64,
}

#[derive(Clone, PartialEq)]
pub(super) enum Integer {
    Constant(i64),
    Cell(Pulse),
    Local(usize),
    Select(Rc<Self>, Rc<Self>, Rc<Self>),
    Binary(u8, Rc<Self>, Rc<Self>),
    Compare(u8, Rc<Self>, Rc<Self>),
}

pub(super) struct Function {
    inputs: Vec<Pulse>,
    bytes: Rc<str>,
}

#[derive(Default)]
pub(super) struct Modules(RefCell<BTreeMap<ModuleKey, Rc<str>>>);

#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct ModuleKey {
    inputs: usize,
    locals: usize,
    results: usize,
    instructions: Vec<u8>,
}

impl Function {
    pub fn has_inputs(&self) -> bool {
        !self.inputs.is_empty()
    }

    pub fn encode(&self) -> (String, String) {
        let inputs = self
            .inputs
            .iter()
            .map(|cell| format!("{}:{}", cell.id, cell.initial))
            .collect::<Vec<_>>()
            .join(",");
        (self.bytes.to_string(), inputs)
    }
}

pub(super) fn press(
    program: &Program<'_>,
    expr: &Expr,
    scope: &Environment,
    span: Span,
) -> Result<(Vec<Pulse>, Function), WebError> {
    let unsupported = || {
        WebError::at(
            span,
            "web event handlers cannot lower this callback to the integer pulse runtime",
        )
    };
    let Value::Event(rite) = evaluate(program, expr, scope, span).map_err(|_| unsupported())?
    else {
        return Err(unsupported());
    };
    let body = &rite.body;
    if rite.parameter_count != 0 || (body.stmts.is_empty() && body.tail.is_none()) {
        return Err(unsupported());
    }
    let mut callback = Callback {
        program,
        scope: &rite.scope,
        code: Code::default(),
        writes: Vec::new(),
        controls: vec![Control::Return],
    };
    callback.code.bytes.extend([0x02, 0x40]); // block (void)
    callback
        .block(body, BTreeMap::new())
        .ok_or_else(unsupported)?;
    if callback.writes.is_empty() {
        return Err(unsupported());
    }
    callback.code.bytes.push(0x0b);
    for (_, index) in &callback.writes {
        callback.code.bytes.push(0x20); // local.get
        unsigned(&mut callback.code.bytes, *index);
    }
    let function = module(program.modules, callback.code, callback.writes.len());
    Ok((
        callback
            .writes
            .into_iter()
            .map(|(pulse, _)| pulse)
            .collect(),
        function,
    ))
}

type Locals = BTreeMap<String, Rc<Integer>>;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Control {
    Return,
    If,
    Break,
    Continue,
}

struct Callback<'a> {
    program: &'a Program<'a>,
    scope: &'a Environment,
    code: Code,
    writes: Vec<(Pulse, usize)>,
    controls: Vec<Control>,
}

impl Callback<'_> {
    fn block(&mut self, body: &Block, mut locals: Locals) -> Option<()> {
        for stmt in &body.stmts {
            match &stmt.node {
                Stmt::Let(vessel) if !vessel.mutable => self.vessel(vessel, &mut locals)?,
                Stmt::If(branch) => self.branch(branch, stmt.span, &locals)?,
                Stmt::While(loop_) => self.while_loop(loop_, stmt.span, &locals)?,
                Stmt::Break(None) => self.jump(Control::Break)?,
                Stmt::Continue => self.jump(Control::Continue)?,
                Stmt::Return(None) => self.jump(Control::Return)?,
                Stmt::Expr(expr) => self.statement(expr, stmt.span, &locals)?,
                _ => return None,
            }
        }
        if let Some(tail) = &body.tail {
            self.statement(&tail.node, tail.span, &locals)?;
        }
        Some(())
    }

    fn vessel(&mut self, vessel: &VesselDecl, locals: &mut Locals) -> Option<()> {
        let init = vessel.init.as_ref()?;
        let value = lower_integer(self.program, self.scope, vessel.span, init, locals)?;
        let alias = self.pulse_place(init, vessel.span, locals);
        let local = match (vessel.ty.as_ref(), alias) {
            (None, Some(cell)) => Rc::new(Integer::Cell(cell)),
            (Some(ty), Some(cell)) if pulse_type(ty) => Rc::new(Integer::Cell(cell)),
            (ty, _) if ty.map_or(true, scalar_type) => {
                emit(&value, &mut self.code, 0)?;
                let slot = self.code.locals;
                self.code.locals += 1;
                self.code.local(0x21, slot);
                Rc::new(Integer::Local(slot))
            }
            _ => return None,
        };
        locals.insert(vessel.name.clone(), local);
        Some(())
    }

    fn pulse_place(&self, expr: &Expr, span: Span, locals: &Locals) -> Option<Pulse> {
        if !stable_place(expr) {
            return None;
        }
        if let Expr::Ident(name) = expr {
            if let Some(local) = locals.get(name) {
                return match local.as_ref() {
                    Integer::Cell(cell) => Some(cell.clone()),
                    _ => None,
                };
            }
        }
        match evaluate(self.program, expr, self.scope, span).ok()? {
            Value::Pulse(cell) => Some(cell),
            _ => None,
        }
    }

    fn jump(&mut self, control: Control) -> Option<()> {
        let depth = self
            .controls
            .iter()
            .rev()
            .position(|&entry| entry == control)?;
        self.code.bytes.push(0x0c); // br
        unsigned(&mut self.code.bytes, depth);
        Some(())
    }

    fn while_loop(&mut self, loop_: &WhileStmt, span: Span, locals: &Locals) -> Option<()> {
        self.code.bytes.extend([0x02, 0x40, 0x03, 0x40]); // block; loop (void)
        self.controls.extend([Control::Break, Control::Continue]);
        let condition = lower_integer(self.program, self.scope, span, &loop_.condition, locals)?;
        emit(&condition, &mut self.code, 0)?;
        self.code.bytes.extend([0xa7, 0x45, 0x0d, 1]); // wrap; eqz; br_if exit
        self.block(&loop_.body, locals.clone())?;
        self.jump(Control::Continue)?;
        self.controls.truncate(self.controls.len() - 2);
        self.code.bytes.extend([0x0b, 0x0b]);
        Some(())
    }

    fn branch(&mut self, branch: &IfExpr, span: Span, locals: &Locals) -> Option<()> {
        let condition = lower_integer(self.program, self.scope, span, &branch.condition, locals)?;
        emit(&condition, &mut self.code, 0)?;
        self.code.bytes.extend([0xa7, 0x04, 0x40]); // i32.wrap_i64; if (void)
        self.controls.push(Control::If);
        self.block(&branch.then_block, locals.clone())?;
        if let Some(other) = &branch.else_branch {
            self.code.bytes.push(0x05);
            self.statement(other, span, locals)?;
        }
        self.code.bytes.push(0x0b);
        self.controls.pop();
        Some(())
    }

    fn statement(&mut self, expr: &Expr, span: Span, locals: &Locals) -> Option<()> {
        match expr {
            Expr::Block(block) => self.block(block, locals.clone()),
            Expr::If(branch) => self.branch(branch, span, locals),
            Expr::Binary(BinOp::Assign, destination, rhs) if stable_place(destination) => {
                let cell = self.pulse_place(destination, span, locals)?;
                let value = lower_integer(self.program, self.scope, span, rhs, locals)?;
                emit(&value, &mut self.code, 0)?;
                let index = input_index(&mut self.code.inputs, &cell);
                self.code.bytes.push(0x21); // local.set
                unsigned(&mut self.code.bytes, index);
                if !self.writes.iter().any(|(pulse, _)| pulse.id == cell.id) {
                    self.writes.push((cell, index));
                }
                Some(())
            }
            _ => None,
        }
    }
}

fn scalar_type(ty: &Type) -> bool {
    matches!(ty, Type::Named { path, args } if args.is_empty()
        && matches!(path.as_slice(), [name] if name == "int" || name == "bool"))
}

fn pulse_type(ty: &Type) -> bool {
    matches!(ty, Type::Named {path, args} if path.as_slice() == ["pulse"]
        && matches!(args.as_slice(), [Type::Named {path, args}]
            if path.as_slice() == ["int"] && args.is_empty()))
}

pub(super) fn integer(
    program: &Program<'_>,
    scope: &Environment,
    span: Span,
    expr: &Expr,
) -> Option<Rc<Integer>> {
    lower_integer(program, scope, span, expr, &Locals::new())
}

fn lower_integer(
    program: &Program<'_>,
    scope: &Environment,
    span: Span,
    expr: &Expr,
    locals: &Locals,
) -> Option<Rc<Integer>> {
    expression(program, scope, span, expr, locals, 0, &Cell::new(0))
}

fn expression(
    program: &Program<'_>,
    scope: &Environment,
    span: Span,
    expr: &Expr,
    locals: &Locals,
    call_depth: u8,
    calls: &Cell<usize>,
) -> Option<Rc<Integer>> {
    let lower = |expr: &Expr| expression(program, scope, span, expr, locals, call_depth, calls);
    let binary = |op, left, right| Some(Rc::new(Integer::Binary(op, left, right)));
    match expr {
        Expr::Call(callee, args) if call_depth < 16 && calls.get() < 2_000 => {
            calls.set(calls.get() + 1);
            let Target::Symbol(id) = program.target(path(callee)?, span)? else {
                return None;
            };
            let rite = program.rite(id)?;
            let body = rite.body.as_ref()?;
            if !rite.generics.is_empty()
                || args.len() != rite.params.len()
                || !rite.ret.as_ref().is_some_and(scalar_type)
                || !rite.params.iter().all(|param| scalar_type(&param.ty))
            {
                return None;
            }
            let bindings = rite
                .params
                .iter()
                .zip(args)
                .map(|(param, arg)| Some((param.name.clone(), lower(arg)?)))
                .collect::<Option<Locals>>()?;
            scalar_body(program, body, bindings, call_depth + 1, calls)
        }
        Expr::Binary(BinOp::And, left, right) => Some(Rc::new(Integer::Select(
            lower(left)?,
            lower(right)?,
            Rc::new(Integer::Constant(0)),
        ))),
        Expr::Binary(BinOp::Or, left, right) => Some(Rc::new(Integer::Select(
            lower(left)?,
            Rc::new(Integer::Constant(1)),
            lower(right)?,
        ))),
        Expr::If(choice) => {
            let otherwise = choice.else_branch.as_deref()?;
            let selected = choice.then_block.tail.as_ref()?;
            if !choice.then_block.stmts.is_empty() {
                return None;
            }
            Some(Rc::new(Integer::Select(
                lower(&choice.condition)?,
                expression(
                    program,
                    scope,
                    selected.span,
                    &selected.node,
                    locals,
                    call_depth,
                    calls,
                )?,
                lower(otherwise)?,
            )))
        }
        Expr::Block(block) if block.stmts.is_empty() => {
            let tail = block.tail.as_ref()?;
            expression(
                program, scope, tail.span, &tail.node, locals, call_depth, calls,
            )
        }
        Expr::Ident(name) if locals.contains_key(name) => Some(Rc::clone(&locals[name])),
        Expr::Binary(op, left, right) => lower_binary(*op, left, right, lower),
        Expr::Unary(UnaryOp::Neg, value) => {
            binary(0x7d, Rc::new(Integer::Constant(0)), lower(value)?)
        }
        Expr::Unary(UnaryOp::Not, value) => Some(Rc::new(Integer::Compare(
            0x51,
            lower(value)?,
            Rc::new(Integer::Constant(0)),
        ))),
        Expr::Int(_) | Expr::Bool(_) | Expr::Ident(_) | Expr::Field(..) | Expr::Index(..)
            if matches!(expr, Expr::Int(_) | Expr::Bool(_)) || stable_place(expr) =>
        {
            match evaluate(program, expr, scope, span).ok()? {
                Value::Pulse(cell) => Some(Rc::new(Integer::Cell(cell))),
                Value::Int(value) => Some(Rc::new(Integer::Constant(value))),
                Value::Bool(value) => Some(Rc::new(Integer::Constant(i64::from(value)))),
                Value::Computed {
                    initial, integer, ..
                } if matches!(*initial, Value::Int(_) | Value::Bool(_)) => integer,
                _ => None,
            }
        }
        _ => None,
    }
}

fn lower_binary(
    op: BinOp,
    left: &Expr,
    right: &Expr,
    lower: impl Fn(&Expr) -> Option<Rc<Integer>>,
) -> Option<Rc<Integer>> {
    let comparison = match op {
        BinOp::Eq => Some(0x51),
        BinOp::Neq => Some(0x52),
        BinOp::Lt => Some(0x53),
        BinOp::Gt => Some(0x55),
        BinOp::Le => Some(0x57),
        BinOp::Ge => Some(0x59),
        _ => None,
    };
    if let Some(op) = comparison {
        return Some(Rc::new(Integer::Compare(op, lower(left)?, lower(right)?)));
    }
    let instruction = match op {
        BinOp::Add => 0x7c,
        BinOp::Sub => 0x7d,
        BinOp::Mul => 0x7e,
        // Positive literal divisors avoid a late divide-by-zero or
        // signed overflow after a pulse changes.
        BinOp::Rem if matches!(right, Expr::Int(value) if *value > 0) => 0x81,
        _ => return None,
    };
    Some(Rc::new(Integer::Binary(
        instruction,
        lower(left)?,
        lower(right)?,
    )))
}

fn scalar_body(
    program: &Program<'_>,
    body: &Block,
    mut locals: Locals,
    call_depth: u8,
    calls: &Cell<usize>,
) -> Option<Rc<Integer>> {
    let (statements, result, span) = if let Some(tail) = body.tail.as_ref() {
        (body.stmts.as_slice(), &tail.node, tail.span)
    } else {
        let (last, statements) = body.stmts.split_last()?;
        let Stmt::Return(Some(result)) = &last.node else {
            return None;
        };
        (statements, result, last.span)
    };
    let scope = Environment::default();
    for statement in statements {
        let Stmt::Let(vessel) = &statement.node else {
            return None;
        };
        if vessel.mutable || !vessel.ty.as_ref().map_or(true, scalar_type) {
            return None;
        }
        let value = expression(
            program,
            &scope,
            vessel.span,
            vessel.init.as_ref()?,
            &locals,
            call_depth,
            calls,
        )?;
        locals.insert(vessel.name.clone(), value);
    }
    expression(program, &scope, span, result, &locals, call_depth, calls)
}

pub(super) fn stable_place(expr: &Expr) -> bool {
    match expr {
        Expr::Ident(_) => true,
        Expr::Field(base, _) => stable_place(base),
        Expr::Index(base, index) => {
            matches!(index.as_ref(), Expr::Int(value) if *value >= 0) && stable_place(base)
        }
        _ => false,
    }
}

pub(super) fn text_choice(
    program: &Program<'_>,
    scope: &Environment,
    span: Span,
    expr: &Expr,
) -> Option<(Rc<Integer>, [String; 2])> {
    let Expr::If(choice) = expr else {
        return None;
    };
    let Expr::Block(otherwise) = choice.else_branch.as_deref()? else {
        return None;
    };
    let literal = |block: &necrosis_syntax::Block| {
        if !block.stmts.is_empty() {
            return None;
        }
        match &block.tail.as_ref()?.node {
            Expr::Str(value) => Some(value.clone()),
            _ => None,
        }
    };
    Some((
        integer(program, scope, span, &choice.condition)?,
        [literal(otherwise)?, literal(&choice.then_block)?],
    ))
}

pub(super) fn derived(
    program: &Program<'_>,
    scope: &Environment,
    span: Span,
    expr: &Expr,
    value: Value,
) -> Value {
    if stable_place(expr) {
        if let Value::Computed {
            initial,
            integer,
            labels,
            ..
        } = value
        {
            return Value::Computed {
                initial,
                integer,
                labels,
                origin: span,
            };
        }
    }
    let value = value.snapshot();
    let (integer, labels) = match &value {
        Value::Int(_) => (integer(program, scope, span, expr), None),
        Value::Bool(_) => (
            integer(program, scope, span, expr),
            Some(["false".to_owned(), "true".to_owned()]),
        ),
        Value::String(_) => {
            let Some((selector, labels)) = text_choice(program, scope, span, expr) else {
                let text = crate::strings::lower(program, scope, span, expr);
                let Value::String(initial) = value else {
                    unreachable!()
                };
                return Value::ComputedText {
                    initial,
                    text,
                    origin: span,
                };
            };
            (Some(selector), Some(labels))
        }
        _ => return value,
    };
    Value::Computed {
        initial: Box::new(value),
        integer,
        labels,
        origin: span,
    }
}

#[derive(Default)]
struct Code {
    bytes: Vec<u8>,
    inputs: Vec<Pulse>,
    locals: usize,
    relocations: Vec<(usize, usize)>,
}

impl Code {
    fn local(&mut self, opcode: u8, slot: usize) {
        self.bytes.push(opcode);
        self.relocations.push((self.bytes.len(), slot));
        self.bytes.extend([0; 2]);
    }
}

pub(super) fn function(program: &Program<'_>, integer: &Integer) -> Option<Function> {
    let mut code = Code::default();
    emit(integer, &mut code, 0)?;
    Some(module(program.modules, code, 1))
}

fn module(cache: &Modules, mut code: Code, result_count: usize) -> Function {
    // Pulse parameters precede declared locals. The code-size bound keeps
    // both indices within two unsigned LEB128 bytes.
    for (offset, slot) in code.relocations {
        let index = code.inputs.len() + slot;
        code.bytes[offset] = u8::try_from(index & 0x7f).expect("LEB128 digit") | 0x80;
        code.bytes[offset + 1] = u8::try_from(index >> 7).expect("local index fits");
    }
    code.bytes.push(0x0b); // end
    let key = ModuleKey {
        inputs: code.inputs.len(),
        locals: code.locals,
        results: result_count,
        instructions: code.bytes,
    };
    let mut cache = cache.0.borrow_mut();
    if cache.len() >= 512 && !cache.contains_key(&key) {
        cache.clear();
    }
    let bytes = cache.get(&key).cloned().unwrap_or_else(|| {
        let bytes = module_bytes(&key);
        cache.insert(key, Rc::clone(&bytes));
        bytes
    });
    Function {
        inputs: code.inputs,
        bytes,
    }
}

fn module_bytes(key: &ModuleKey) -> Rc<str> {
    let mut bytes = b"\0asm\x01\0\0\0".to_vec();
    let mut signature = vec![1, 0x60];
    unsigned(&mut signature, key.inputs);
    signature.resize(signature.len() + key.inputs, 0x7e);
    unsigned(&mut signature, key.results);
    signature.resize(signature.len() + key.results, 0x7e);
    section(&mut bytes, 1, &signature);
    section(&mut bytes, 3, &[1, 0]);
    section(&mut bytes, 7, b"\x01\x03run\x00\x00");
    let mut bodies = vec![1];
    let mut instructions = Vec::new();
    if key.locals == 0 {
        instructions.push(0);
    } else {
        instructions.push(1);
        unsigned(&mut instructions, key.locals);
        instructions.push(0x7e);
    }
    instructions.extend(&key.instructions);
    unsigned(&mut bodies, instructions.len());
    bodies.extend(instructions);
    section(&mut bytes, 10, &bodies);
    Rc::from(
        bytes
            .iter()
            .map(u8::to_string)
            .collect::<Vec<_>>()
            .join(","),
    )
}

fn emit(integer: &Integer, code: &mut Code, depth: usize) -> Option<()> {
    // Bound expansion when a derived expression reuses earlier results.
    if depth >= 128 || code.bytes.len() >= 12_000 {
        return None;
    }
    match integer {
        Integer::Local(slot) => code.local(0x20, *slot),
        Integer::Select(condition, yes, no) => {
            emit(condition, code, depth + 1)?;
            code.bytes.extend([0xa7, 0x04, 0x7e]); // i32.wrap_i64; if (i64)
            emit(yes, code, depth + 1)?;
            code.bytes.push(0x05);
            emit(no, code, depth + 1)?;
            code.bytes.push(0x0b);
        }
        Integer::Constant(value) => {
            code.bytes.push(0x42);
            signed(&mut code.bytes, *value);
        }
        Integer::Cell(cell) => {
            let index = input_index(&mut code.inputs, cell);
            code.bytes.push(0x20);
            unsigned(&mut code.bytes, index);
        }
        Integer::Binary(op, left, right) | Integer::Compare(op, left, right) => {
            emit(left, code, depth + 1)?;
            emit(right, code, depth + 1)?;
            code.bytes.push(*op);
            if matches!(integer, Integer::Compare(..)) {
                code.bytes.push(0xad); // i64.extend_i32_u
            }
        }
    }
    Some(())
}

fn input_index(inputs: &mut Vec<Pulse>, cell: &Pulse) -> usize {
    if let Some(index) = inputs.iter().position(|input| input.id == cell.id) {
        return index;
    }
    inputs.push(cell.clone());
    inputs.len() - 1
}

fn section(module: &mut Vec<u8>, tag: u8, bytes: &[u8]) {
    module.push(tag);
    unsigned(module, bytes.len());
    module.extend_from_slice(bytes);
}

fn unsigned(bytes: &mut Vec<u8>, mut value: usize) {
    while value >= 0x80 {
        bytes.push(u8::try_from(value & 0x7f).expect("LEB128 digit") | 0x80);
        value >>= 7;
    }
    bytes.push(u8::try_from(value).expect("LEB128 digit"));
}

fn signed(bytes: &mut Vec<u8>, mut value: i64) {
    loop {
        let digit = u8::try_from(value & 0x7f).expect("LEB128 digit");
        value >>= 7;
        if (value == 0 && digit & 0x40 == 0) || (value == -1 && digit & 0x40 != 0) {
            bytes.push(digit);
            break;
        }
        bytes.push(digit | 0x80);
    }
}
