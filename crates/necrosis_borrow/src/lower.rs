mod places;

use std::collections::{BTreeMap, BTreeSet};
use std::ptr::NonNull;

use necrosis_diags::Span;
use necrosis_infer::{Inferred, Ty};
use necrosis_syntax::{
    BinOp, Block, Expr, ForStmt, IfExpr, MatchExpr, Pattern, RiteDecl, Stmt, Type, UnaryOp,
    WhileStmt,
};

type Site = (u32, u32, u32);
pub(crate) type ConstructorSites<'a> = BTreeMap<Site, BTreeSet<&'a [String]>>;
pub(crate) type CallRegions<'a> = BTreeMap<Site, BTreeMap<&'a [String], Vec<usize>>>;

pub(crate) fn site(span: Span) -> Site {
    (span.file.0, span.start, span.end)
}

pub(crate) type BindingId = usize;
type BlockId = usize;

#[derive(Default)]
pub(crate) struct Graph {
    pub(crate) blocks: Vec<BasicBlock>,
    pub(crate) bindings: Vec<Binding>,
    pub(crate) loans: Vec<Loan>,
    pub(crate) parameter_count: usize,
    pub(crate) parameter_regions: Vec<Option<String>>,
    pub(crate) result_region: Option<String>,
    returns_reference: bool,
}

#[derive(Default)]
pub(crate) struct BasicBlock {
    pub(crate) events: Vec<Event>,
    pub(crate) successors: Vec<BlockId>,
}

pub(crate) struct Binding {
    pub(crate) name: String,
    pub(crate) span: Span,
    pub(crate) report_unused: bool,
    ty: Ty,
    copy: bool,
    pub(crate) copy_pointee: Option<bool>,
}

pub(crate) struct Loan {
    pub(crate) lender: BindingId,
    pub(crate) fields: Vec<String>,
    pub(crate) origin: Span,
    pub(crate) mutable: bool,
    pub(crate) indirect: bool,
}

#[derive(Default)]
struct Scope {
    names: BTreeMap<String, BindingId>,
    declared: Vec<BindingId>,
}

pub(crate) struct Event {
    pub(crate) binding: BindingId,
    pub(crate) fields: Vec<String>,
    pub(crate) span: Span,
    pub(crate) kind: EventKind,
}

#[derive(Clone, Copy)]
pub(crate) enum EventKind {
    Uninitialized,
    Write,
    Read,
    Move,
    StoreBorrow(usize),
    StoreAlias { source: BindingId, moved: bool },
    ExtendAlias { source: BindingId, moved: bool },
    DerefWrite,
    MutBorrow,
    ReserveBorrow,
    ActivateBorrow(usize),
    EndScope,
    Escape,
    EscapeBorrow { indirect: bool },
}

pub(crate) fn lower(
    rite: &RiteDecl,
    inferred: &Inferred,
    constructors: &ConstructorSites<'_>,
    call_regions: &CallRegions<'_>,
) -> Result<Graph, Span> {
    let mut lower = Lower {
        inferred,
        constructors,
        call_regions,
        call_results: BTreeMap::new(),
        graph: Graph {
            blocks: vec![BasicBlock::default()],
            parameter_regions: rite.params.iter().map(|param| region(&param.ty)).collect(),
            result_region: rite.ret.as_ref().and_then(region),
            returns_reference: matches!(rite.ret, Some(Type::Ref { .. } | Type::RegionRef { .. })),
            ..Graph::default()
        },
        scopes: vec![Scope::default()],
        loops: Vec::new(),
        current: Some(0),
    };
    for param in &rite.params {
        lower.bind(&param.name, param.span, false, true)?;
    }
    lower.graph.parameter_count = rite.params.len();
    if let Some(body) = &rite.body {
        lower.block_value(body, true)?;
    }
    Ok(lower.graph)
}

#[derive(Clone, Copy)]
struct Loop {
    header: BlockId,
    exit: BlockId,
    exits: bool,
    scope_depth: usize,
}

struct Lower<'a> {
    inferred: &'a Inferred,
    constructors: &'a ConstructorSites<'a>,
    call_regions: &'a CallRegions<'a>,
    call_results: BTreeMap<NonNull<Expr>, BindingId>,
    graph: Graph,
    scopes: Vec<Scope>,
    loops: Vec<Loop>,
    current: Option<BlockId>,
}

impl Lower<'_> {
    fn node(&mut self) -> BlockId {
        let id = self.graph.blocks.len();
        self.graph.blocks.push(BasicBlock::default());
        id
    }

    fn link(&mut self, from: BlockId, to: BlockId) {
        self.graph.blocks[from].successors.push(to);
    }

    fn event(&mut self, binding: BindingId, span: Span, kind: EventKind) {
        self.place_event(binding, Vec::new(), span, kind);
    }

    fn place_event(
        &mut self,
        binding: BindingId,
        fields: Vec<String>,
        span: Span,
        kind: EventKind,
    ) {
        if let Some(id) = self.current {
            self.graph.blocks[id].events.push(Event {
                binding,
                fields,
                span,
                kind,
            });
        }
    }

    fn binding(&self, name: &str) -> Option<BindingId> {
        self.scopes
            .iter()
            .rev()
            .find_map(|scope| scope.names.get(name).copied())
    }

    fn bind(
        &mut self,
        name: &str,
        span: Span,
        vessel: bool,
        initialized: bool,
    ) -> Result<BindingId, Span> {
        let ty = self.inferred.local(name, span).ok_or(span)?;
        let copy = self.inferred.is_copy(ty).ok_or(span)?;
        let id = self.graph.bindings.len();
        self.graph.bindings.push(Binding {
            name: name.into(),
            span,
            report_unused: vessel && !name.starts_with('_'),
            ty: ty.clone(),
            copy,
            copy_pointee: match ty {
                Ty::Ref { inner, .. } => Some(self.inferred.is_copy(inner) == Some(true)),
                _ => None,
            },
        });
        let scope = self.scopes.last_mut().expect("lexical scope");
        scope.names.insert(name.into(), id);
        scope.declared.push(id);
        self.event(
            id,
            span,
            if initialized {
                EventKind::Write
            } else {
                EventKind::Uninitialized
            },
        );
        Ok(id)
    }

    fn use_name(&mut self, name: &str, span: Span, consume: bool) {
        if let Some(id) = self.binding(name) {
            let kind = if consume && !self.graph.bindings[id].copy {
                EventKind::Move
            } else {
                EventKind::Read
            };
            self.event(id, span, kind);
        }
    }

    fn block(&mut self, block: &Block) -> Result<(), Span> {
        self.block_value(block, false)
    }

    fn block_value(&mut self, block: &Block, returning: bool) -> Result<(), Span> {
        self.scopes.push(Scope::default());
        for stmt in &block.stmts {
            if self.current.is_none() {
                break;
            }
            self.statement(&stmt.node, stmt.span)?;
        }
        if self.current.is_some() {
            if let Some(tail) = &block.tail {
                self.branch_value(&tail.node, tail.span, returning)?;
            }
        }
        self.end_scopes(self.scopes.len() - 1, scope_end(block.span));
        self.scopes.pop();
        Ok(())
    }

    fn end_scopes(&mut self, depth: usize, span: Span) {
        if let Some(current) = self.current {
            let events = &mut self.graph.blocks[current].events;
            for scope in self.scopes[depth..].iter().rev() {
                events.extend(scope.declared.iter().rev().map(|&binding| Event {
                    binding,
                    fields: Vec::new(),
                    span,
                    kind: EventKind::EndScope,
                }));
            }
        }
    }

    fn statement(&mut self, stmt: &Stmt, span: Span) -> Result<(), Span> {
        match stmt {
            Stmt::Let(decl) => {
                let reference = if let Some(init) = &decl.init {
                    self.expr(init, decl.span, true)?;
                    let reference_typed = self
                        .inferred
                        .local(&decl.name, decl.span)
                        .is_some_and(carries_loan);
                    if reference_typed && self.current.is_some() {
                        self.reference_source(init, decl.span)?
                    } else {
                        None
                    }
                } else {
                    None
                };
                if self.current.is_some() {
                    let binding = self.bind(
                        &decl.name,
                        decl.span,
                        true,
                        decl.init.is_some() && reference.is_none(),
                    )?;
                    if let Some(reference) = reference {
                        self.event(binding, decl.span, reference);
                    }
                }
            }
            Stmt::Fossil(decl) => {
                self.expr(&decl.value, decl.span, true)?;
                if self.current.is_some() {
                    let reference_typed = self
                        .inferred
                        .local(&decl.name, decl.span)
                        .is_some_and(carries_loan);
                    let reference = if reference_typed {
                        self.reference_source(&decl.value, decl.span)?
                    } else {
                        None
                    };
                    let binding = self.bind(&decl.name, decl.span, false, reference.is_none())?;
                    if let Some(reference) = reference {
                        self.event(binding, decl.span, reference);
                    }
                }
            }
            Stmt::Return(value) => {
                if let Some(expr) = value {
                    self.return_value(expr, span)?;
                }
                self.current = None;
            }
            Stmt::If(node) => self.if_expr(node, span, false)?,
            Stmt::Expr(expr) => self.expr(expr, span, true)?,
            Stmt::While(node) => self.while_loop(node, span)?,
            Stmt::For(node) => self.for_loop(node, span)?,
            Stmt::Break(value) => {
                if let Some(value) = value {
                    self.expr(value, span, true)?;
                }
                self.loop_jump(true, span)?;
            }
            Stmt::Continue => self.loop_jump(false, span)?,
            Stmt::Match(node) => self.match_expr(node, span, false)?,
        }
        Ok(())
    }

    fn enter_loop(&mut self) -> Option<Loop> {
        let previous = self.current?;
        let header = self.node();
        let exit = self.node();
        let targets = Loop {
            header,
            exit,
            exits: false,
            scope_depth: self.scopes.len(),
        };
        self.link(previous, header);
        self.current = Some(header);
        self.loops.push(targets);
        Some(targets)
    }

    fn loop_jump(&mut self, exiting: bool, span: Span) -> Result<(), Span> {
        let targets = *self.loops.last().ok_or(span)?;
        if let Some(from) = self.current {
            self.end_scopes(targets.scope_depth, span);
            let destination = if exiting {
                self.loops.last_mut().expect("entered loop").exits = true;
                targets.exit
            } else {
                targets.header
            };
            self.link(from, destination);
            self.current = None;
        }
        Ok(())
    }

    fn leave_loop(&mut self) {
        let targets = self.loops.pop().expect("entered loop");
        if let Some(body_end) = self.current {
            self.link(body_end, targets.header);
        }
        self.current = targets.exits.then_some(targets.exit);
    }

    fn while_loop(&mut self, node: &WhileStmt, span: Span) -> Result<(), Span> {
        let Some(targets) = self.enter_loop() else {
            return Ok(());
        };
        self.expr(&node.condition, span, true)?;
        if let Some(test) = self.current.take() {
            if !matches!(node.condition, Expr::Bool(true)) {
                self.link(test, targets.exit);
                self.loops.last_mut().expect("entered loop").exits = true;
            }
            if !matches!(node.condition, Expr::Bool(false)) {
                let body = self.node();
                self.link(test, body);
                self.current = Some(body);
                self.block(&node.body)?;
            }
        }
        self.leave_loop();
        Ok(())
    }

    fn for_loop(&mut self, node: &ForStmt, span: Span) -> Result<(), Span> {
        // The iterable is evaluated once. Each visit to the header can
        // produce an item or end iteration.
        self.expr(&node.iterable, span, true)?;
        let Some(targets) = self.enter_loop() else {
            return Ok(());
        };
        self.link(targets.header, targets.exit);
        self.loops.last_mut().expect("entered loop").exits = true;
        let body = self.node();
        self.link(targets.header, body);
        self.current = Some(body);
        self.scopes.push(Scope::default());
        self.bind(&node.binding, node.body.span, false, true)?;
        self.block(&node.body)?;
        self.end_scopes(self.scopes.len() - 1, scope_end(node.body.span));
        self.scopes.pop();
        self.leave_loop();
        Ok(())
    }

    fn split(&mut self) -> Option<(BlockId, BlockId)> {
        let from = self.current?;
        let first = self.node();
        let second = self.node();
        self.link(from, first);
        self.link(from, second);
        Some((first, second))
    }

    fn join(&mut self, first: Option<BlockId>, second: Option<BlockId>) {
        self.current = match (first, second) {
            (Some(first), Some(second)) => {
                let join = self.node();
                self.link(first, join);
                self.link(second, join);
                Some(join)
            }
            (only, None) | (None, only) => only,
        };
    }

    fn if_expr(&mut self, node: &IfExpr, span: Span, returning: bool) -> Result<(), Span> {
        self.expr(&node.condition, span, true)?;
        match node.condition.as_ref() {
            Expr::Bool(true) => return self.block_value(&node.then_block, returning),
            Expr::Bool(false) => {
                if let Some(expr) = &node.else_branch {
                    self.branch_value(expr, span, returning)?;
                }
                return Ok(());
            }
            _ => {}
        }
        if let Some((then, otherwise)) = self.split() {
            self.current = Some(then);
            self.block_value(&node.then_block, returning)?;
            let then = self.current;
            self.current = Some(otherwise);
            if let Some(expr) = &node.else_branch {
                self.branch_value(expr, span, returning)?;
            }
            self.join(then, self.current);
        }
        Ok(())
    }

    fn match_expr(&mut self, node: &MatchExpr, span: Span, returning: bool) -> Result<(), Span> {
        if self.inferred.deferred.contains(&span) {
            return Err(span);
        }
        self.expr(&node.scrutinee, span, true)?;
        let source = if self.carries_reference(&node.scrutinee, span) {
            self.reference_source(&node.scrutinee, span)?
                .map(|origin| self.hold_reference(origin, span))
        } else {
            None
        };
        let Some(dispatch) = self.current.take() else {
            return Ok(());
        };
        let mut exits = Vec::new();
        for arm in &node.arms {
            if self.inferred.unreachable_match_arm(arm.span) {
                continue;
            }
            let start = self.node();
            self.link(dispatch, start);
            self.current = Some(start);
            self.scopes.push(Scope::default());
            self.bind_pattern(&arm.pattern, arm.span, source)?;
            self.branch_value(&arm.body, arm.span, returning)?;
            self.end_scopes(self.scopes.len() - 1, arm.span);
            self.scopes.pop();
            exits.extend(self.current.take());
        }
        if !exits.is_empty() {
            let join = self.node();
            for exit in exits {
                self.link(exit, join);
            }
            self.current = Some(join);
        }
        if let Some(source) = source {
            self.event(source, span, EventKind::EndScope);
        }
        Ok(())
    }

    fn bind_pattern(
        &mut self,
        node: &Pattern,
        span: Span,
        source: Option<BindingId>,
    ) -> Result<(), Span> {
        match node {
            Pattern::Ident(name) | Pattern::Binding(name)
                if self.inferred.local(name, span).is_some() =>
            {
                let target = self.bind(name, span, false, true)?;
                if let Some(source) =
                    source.filter(|_| carries_loan(&self.graph.bindings[target].ty))
                {
                    self.event(
                        target,
                        span,
                        EventKind::StoreAlias {
                            source,
                            moved: false,
                        },
                    );
                }
            }
            Pattern::Tuple(items) | Pattern::Variant(_, items) => {
                for item in items {
                    self.bind_pattern(item, span, source)?;
                }
            }
            Pattern::Struct(_, fields) => {
                for (_, pattern) in fields {
                    self.bind_pattern(pattern, span, source)?;
                }
            }
            Pattern::Ident(_) | Pattern::Binding(_) | Pattern::Wildcard | Pattern::Literal(_) => {}
        }
        Ok(())
    }

    fn reference_source(&mut self, value: &Expr, span: Span) -> Result<Option<EventKind>, Span> {
        match value {
            Expr::Ident(name) => Ok(self.binding(name).map(|source| EventKind::StoreAlias {
                source,
                moved: !self.graph.bindings[source].copy,
            })),
            Expr::Path(_) => Ok(None),
            Expr::Unary(op @ (UnaryOp::Ref | UnaryOp::RefMut), operand) => {
                self.loan_source(operand, span, *op == UnaryOp::RefMut)
            }
            Expr::Method(receiver, name, args) => {
                self.method_result_source(receiver, name, args, span)
            }
            Expr::Call(callee, _) => {
                let source = *self
                    .call_results
                    .get(&NonNull::from(callee.as_ref()))
                    .ok_or(span)?;
                Ok(Some(EventKind::StoreAlias {
                    source,
                    moved: true,
                }))
            }
            _ => Err(span),
        }
    }

    fn named_reference(&self, value: &Expr, span: Span) -> Result<BindingId, Span> {
        let Expr::Ident(name) = value else {
            return Err(span);
        };
        self.binding(name)
            .filter(|&id| self.graph.bindings[id].copy_pointee.is_some())
            .ok_or(span)
    }

    fn return_value(&mut self, value: &Expr, span: Span) -> Result<(), Span> {
        match value {
            Expr::Call(callee, ..)
                if self.graph.returns_reference && self.call_regions(callee, span).is_none() =>
            {
                return Err(span);
            }
            Expr::Block(block) => return self.block_value(block, true),
            Expr::If(node) => return self.if_expr(node, span, true),
            Expr::Match(node) => return self.match_expr(node, span, true),
            _ => {}
        }
        self.expr(value, span, true)?;
        match value {
            Expr::Ident(name) => {
                if let Some(id) = self
                    .binding(name)
                    .filter(|&id| carries_loan(&self.graph.bindings[id].ty))
                {
                    self.event(id, span, EventKind::Escape);
                }
            }
            Expr::Unary(UnaryOp::Ref | UnaryOp::RefMut, operand) => {
                self.escape_borrow(operand, span)?;
            }
            Expr::Method(..) | Expr::Call(..) if self.carries_reference(value, span) => {
                if let Some(origin) = self.reference_source(value, span)? {
                    let holder = self.hold_reference(origin, span);
                    self.event(holder, span, EventKind::Escape);
                }
            }
            _ if self.carries_reference(value, span) => return Err(span),
            _ => {}
        }
        Ok(())
    }

    fn branch_value(&mut self, value: &Expr, span: Span, returning: bool) -> Result<(), Span> {
        if returning {
            self.return_value(value, span)
        } else {
            self.expr(value, span, true)
        }
    }

    fn assignment(&mut self, target: &Expr, value: &Expr, span: Span) -> Result<(), Span> {
        if !matches!(target, Expr::Ident(_)) && self.carries_reference(value, span) {
            return Err(span);
        }
        self.expr(value, span, true)?;
        match target {
            Expr::Ident(name) => {
                if let Some(id) = self.binding(name) {
                    let kind = if carries_loan(&self.graph.bindings[id].ty) {
                        self.reference_source(value, span)?
                            .unwrap_or(EventKind::Write)
                    } else {
                        EventKind::Write
                    };
                    self.event(id, span, kind);
                }
            }
            Expr::Field(..) | Expr::Index(..) => self.write_projection(target, span)?,
            Expr::Unary(UnaryOp::Deref, reference) => {
                let id = self.named_reference(reference, span)?;
                self.event(id, span, EventKind::DerefWrite);
            }
            _ => return Err(span),
        }
        Ok(())
    }

    fn call(&mut self, callee: &Expr, args: &[Expr], span: Span) -> Result<(), Span> {
        let path: Option<&[String]> = match callee {
            Expr::Ident(name) => Some(std::slice::from_ref(name)),
            Expr::Path(path) => Some(path),
            _ => None,
        };
        let variant = path.is_some_and(|path| {
            self.constructors
                .get(&site(span))
                .is_some_and(|sites| sites.contains(path))
        });
        if variant && args.iter().any(|arg| self.carries_reference(arg, span)) {
            return Err(span);
        }
        self.expr(callee, span, false)?;
        let held = self.call_arguments(args, span)?;
        if let Some(positions) = self.call_regions(callee, span) {
            let mut lenders = positions
                .iter()
                .map(|&position| held.get(position).copied().flatten());
            let first = lenders.next().flatten().ok_or(span)?;
            let rest = lenders.collect::<Option<Vec<_>>>().ok_or(span)?;
            let result = self.hold_reference(
                EventKind::StoreAlias {
                    source: first,
                    moved: false,
                },
                span,
            );
            for source in rest {
                self.event(
                    result,
                    span,
                    EventKind::ExtendAlias {
                        source,
                        moved: false,
                    },
                );
            }
            self.call_results.insert(NonNull::from(callee), result);
        }
        self.release_arguments(held.into_iter().flatten().collect(), span);
        Ok(())
    }

    fn call_regions(&self, callee: &Expr, span: Span) -> Option<&[usize]> {
        let path = match callee {
            Expr::Ident(name) if self.binding(name).is_none() => std::slice::from_ref(name),
            Expr::Path(path) => path,
            _ => return None,
        };
        self.call_regions
            .get(&site(span))?
            .get(path)
            .map(Vec::as_slice)
    }

    fn call_arguments(
        &mut self,
        args: &[Expr],
        span: Span,
    ) -> Result<Vec<Option<BindingId>>, Span> {
        let mut held = Vec::new();
        for arg in args {
            self.expr(arg, span, true)?;
            let origin = if self.carries_reference(arg, span) {
                self.reference_source(arg, span)?
            } else {
                None
            };
            held.push(origin.map(|origin| self.hold_reference(origin, span)));
        }
        Ok(held)
    }

    fn hold_reference(&mut self, origin: EventKind, span: Span) -> BindingId {
        let holder = self.graph.bindings.len();
        self.graph.bindings.push(Binding {
            name: String::new(),
            span,
            report_unused: false,
            ty: Ty::Void,
            copy: false,
            copy_pointee: None,
        });
        self.event(holder, span, origin);
        holder
    }

    fn release_arguments(&mut self, held: Vec<BindingId>, span: Span) {
        for &holder in &held {
            self.event(holder, span, EventKind::Read);
        }
        for holder in held {
            self.event(holder, span, EventKind::EndScope);
        }
    }

    fn compound<'a>(
        &mut self,
        parts: impl Iterator<Item = &'a Expr>,
        span: Span,
    ) -> Result<(), Span> {
        for part in parts {
            if self.carries_reference(part, span) {
                return Err(span);
            }
            self.expr(part, span, true)?;
        }
        Ok(())
    }

    fn carries_reference(&self, value: &Expr, span: Span) -> bool {
        if let Some(ty) = self.inferred.expression(value) {
            return carries_loan(ty);
        }
        match value {
            Expr::Unary(UnaryOp::Ref | UnaryOp::RefMut, _) => true,
            Expr::Ident(name) => self
                .binding(name)
                .is_some_and(|id| carries_loan(&self.graph.bindings[id].ty)),
            Expr::Method(receiver, name, _) => self
                .method_result(receiver, name, span)
                .is_some_and(carries_loan),
            Expr::Call(callee, _) => self.call_regions(callee, span).is_some(),
            Expr::Block(block) => block
                .tail
                .as_ref()
                .is_some_and(|tail| self.carries_reference(&tail.node, tail.span)),
            Expr::If(node) => {
                node.then_block
                    .tail
                    .as_ref()
                    .is_some_and(|tail| self.carries_reference(&tail.node, tail.span))
                    || node
                        .else_branch
                        .as_ref()
                        .is_some_and(|other| self.carries_reference(other, span))
            }
            _ => false,
        }
    }

    fn expr(&mut self, expr: &Expr, span: Span, consume: bool) -> Result<(), Span> {
        if self.current.is_none() {
            return Ok(());
        }
        match expr {
            Expr::Ident(name) => self.use_name(name, span, consume),
            Expr::Binary(BinOp::Assign, target, value) => self.assignment(target, value, span)?,
            Expr::Binary(op @ (BinOp::And | BinOp::Or), left, right) => {
                self.expr(left, span, true)?;
                if let Expr::Bool(value) = left.as_ref() {
                    if *value == (*op == BinOp::And) {
                        self.expr(right, span, true)?;
                    }
                } else if let Some((evaluate, skip)) = self.split() {
                    self.current = Some(evaluate);
                    self.expr(right, span, true)?;
                    self.join(self.current, Some(skip));
                }
            }
            Expr::Binary(_, left, right) | Expr::Range(left, right, _) => {
                self.expr(left, span, true)?;
                self.expr(right, span, true)?;
            }
            Expr::Unary(op @ (UnaryOp::Ref | UnaryOp::RefMut), value) => {
                self.read_borrow(value, span, *op == UnaryOp::RefMut)?;
            }
            Expr::Unary(UnaryOp::Deref, reference) if consume => {
                let id = self.named_reference(reference, span)?;
                if self.graph.bindings[id].copy_pointee != Some(true) {
                    return Err(span);
                }
                self.event(id, span, EventKind::Read);
            }
            Expr::Unary(UnaryOp::Not | UnaryOp::Neg | UnaryOp::Owned, value)
            | Expr::NamedArgument(_, value) => {
                self.expr(value, span, true)?;
            }
            Expr::Call(callee, args) => self.call(callee, args, span)?,
            Expr::Method(receiver, name, args) => self.method_call(receiver, name, args, span)?,
            Expr::Tuple(items) | Expr::Array(items) => self.compound(items.iter(), span)?,
            Expr::Struct(_, fields) | Expr::Record(fields) => {
                self.compound(fields.iter().map(|(_, item)| item), span)?;
            }
            Expr::If(node) => self.if_expr(node, span, false)?,
            Expr::Match(node) => self.match_expr(node, span, false)?,
            Expr::Try(value) => self.expr(value, span, true)?,
            Expr::Block(block) => self.block(block)?,
            Expr::Return(value) => {
                self.return_value(value, span)?;
                self.current = None;
            }
            Expr::Path(_)
            | Expr::Int(_)
            | Expr::Float(_)
            | Expr::Bool(_)
            | Expr::Char(_)
            | Expr::Str(_)
            | Expr::Color(_)
            | Expr::Length(..)
            | Expr::Duration(..)
            | Expr::Underscore => {}
            Expr::Field(..) | Expr::Index(..) => self.read_projection(expr, span, consume)?,
            Expr::Unary(UnaryOp::Deref, _) | Expr::Closure(..) => return Err(span),
        }
        Ok(())
    }
}

fn scope_end(span: Span) -> Span {
    Span {
        start: span.end.saturating_sub(1),
        ..span
    }
}

fn region(ty: &Type) -> Option<String> {
    match ty {
        Type::RegionRef { lifetime, .. } => Some(lifetime.clone()),
        _ => None,
    }
}

fn carries_loan(ty: &Ty) -> bool {
    match ty {
        Ty::Ref { .. } => true,
        Ty::Option(inner) => carries_loan(inner),
        Ty::Result(ok, error) => carries_loan(ok) || carries_loan(error),
        _ => false,
    }
}
