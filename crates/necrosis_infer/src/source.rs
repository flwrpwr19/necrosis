//! Type inference for resolved core-language declarations and expressions.

mod aliases;
mod operators;
mod patterns;
mod places;
mod records;

use std::collections::{BTreeMap, BTreeSet};

use necrosis_diags::{Lesion, Severity, Span};
use necrosis_resolve::{Resolved, SymbolId, Target};
use necrosis_syntax::{Block, Expr, IfExpr, Param, RiteDecl, Stmt, TomeItem, Type, VesselDecl};

use crate::{BindingMode, Scheme, Solver, Ty, TypeError};

/// The types inferred so far, alongside diagnostics and unsupported regions.
#[derive(Debug, Default)]
pub struct Inferred {
    symbols: BTreeMap<usize, Ty>,
    records: BTreeMap<usize, records::RecordShape>,
    generic_names: BTreeMap<usize, Vec<String>>,
    locals: BTreeMap<Site, BTreeMap<String, Ty>>,
    pub lesions: Vec<Lesion>,
    pub deferred: Vec<Span>,
}

impl Inferred {
    /// Return the inferred type of a project-level declaration.
    #[must_use]
    pub fn symbol(&self, symbol: SymbolId) -> Option<&Ty> {
        self.symbols.get(&symbol.0)
    }

    /// Type of a lexical binding, keyed by its declaration site.
    #[must_use]
    pub fn local(&self, name: &str, span: Span) -> Option<&Ty> {
        self.locals.get(&site(span))?.get(name)
    }

    /// Type of a named record field after applying the receiver's arguments.
    #[must_use]
    pub fn field(&self, receiver: &Ty, name: &str) -> Option<Ty> {
        let Ty::Named(id, args) = receiver else {
            return None;
        };
        self.records
            .get(&id.0)?
            .field(*id, self.generic_names.get(&id.0)?, args, name)
    }
}

/// Check supported core syntax after name resolution succeeds.
///
/// Deferred regions are recorded explicitly so callers can distinguish
/// partial coverage from a successful check of the whole project.
#[must_use]
pub fn infer(resolved: &Resolved) -> Inferred {
    if resolved
        .lesions
        .iter()
        .any(|lesion| lesion.severity == Severity::Error)
    {
        return Inferred {
            lesions: resolved.lesions.clone(),
            ..Inferred::default()
        };
    }
    let mut checker = Checker::new(resolved);
    for (_, parsed) in &resolved.tomes {
        for item in &parsed.tome.items {
            checker.register_record(&item.node, item.span);
            checker.register_alias(&item.node, item.span);
        }
    }
    for (_, parsed) in &resolved.tomes {
        for item in &parsed.tome.items {
            checker.declare(&item.node, item.span);
        }
    }
    for (_, parsed) in &resolved.tomes {
        for item in &parsed.tome.items {
            checker.item(&item.node, item.span);
        }
    }
    checker.finish()
}

type Site = (u32, u32, u32);

fn site(span: Span) -> Site {
    (span.file.0, span.start, span.end)
}

struct Local {
    scheme: Option<Scheme>,
    span: Span,
    mutable: bool,
}

struct Checker<'a> {
    solver: Solver,
    globals: BTreeMap<usize, Ty>,
    mutable_globals: BTreeSet<usize>,
    generic_names: BTreeMap<usize, Vec<String>>,
    aliases: BTreeMap<usize, aliases::Alias>,
    alias_schemes: BTreeMap<usize, Option<Scheme>>,
    active_aliases: BTreeSet<usize>,
    records: BTreeMap<usize, records::RecordShape>,
    active_generic_owner: Option<SymbolId>,
    declarations: BTreeMap<(Site, &'a str), SymbolId>,
    references: BTreeMap<Site, BTreeMap<&'a [String], Target>>,
    definitions: &'a [necrosis_resolve::Definition],
    locals: Vec<BTreeMap<String, Local>>,
    local_types: BTreeMap<Site, BTreeMap<String, Ty>>,
    lesions: Vec<Lesion>,
    deferred: Vec<Span>,
}

impl<'a> Checker<'a> {
    fn new(resolved: &'a Resolved) -> Self {
        let declarations = resolved
            .definitions
            .iter()
            .enumerate()
            .filter(|(_, definition)| definition.kind.is_some())
            .map(|(index, definition)| {
                (
                    (site(definition.span), definition.name.as_str()),
                    SymbolId(index),
                )
            })
            .collect();
        let mut references = BTreeMap::<_, BTreeMap<_, _>>::new();
        for reference in &resolved.references {
            references
                .entry(site(reference.span))
                .or_default()
                .entry(reference.path.as_slice())
                .or_insert(reference.target);
        }
        Self {
            solver: Solver::default(),
            globals: BTreeMap::new(),
            mutable_globals: BTreeSet::new(),
            generic_names: BTreeMap::new(),
            records: BTreeMap::new(),
            active_generic_owner: None,
            aliases: BTreeMap::new(),
            alias_schemes: BTreeMap::new(),
            active_aliases: BTreeSet::new(),
            declarations,
            references,
            definitions: &resolved.definitions,
            locals: Vec::new(),
            local_types: BTreeMap::new(),
            lesions: Vec::new(),
            deferred: Vec::new(),
        }
    }

    fn finish(mut self) -> Inferred {
        self.deferred.sort_by_key(|span| site(*span));
        self.deferred.dedup();
        Inferred {
            symbols: self
                .globals
                .into_iter()
                .map(|(id, ty)| (id, self.solver.normalize(&ty)))
                .collect(),
            locals: self
                .local_types
                .into_iter()
                .map(|(site, entries)| {
                    let entries = entries
                        .into_iter()
                        .map(|(name, ty)| (name, self.solver.normalize(&ty)))
                        .collect();
                    (site, entries)
                })
                .collect(),
            records: self
                .records
                .into_iter()
                .map(|(id, shape)| (id, shape.normalize(&self.solver)))
                .collect(),
            generic_names: self.generic_names,
            lesions: self.lesions,
            deferred: self.deferred,
        }
    }

    fn defer<T>(&mut self, span: Span) -> Option<T> {
        self.deferred.push(span);
        None
    }

    fn target(&self, path: &[String], span: Span) -> Option<Target> {
        self.references.get(&site(span))?.get(path).copied()
    }

    fn declare(&mut self, item: &TomeItem, span: Span) {
        let (name, ty) = match item {
            TomeItem::Expose(inner) => {
                self.declare(&inner.node, span);
                return;
            }
            TomeItem::Rite(rite) => (&rite.name, self.signature(rite, span)),
            TomeItem::Tissue(record) => {
                self.declare_fields(record, span);
                return;
            }
            TomeItem::TypeAlias(decl) => {
                if let Some(id) = self.declaration(&decl.name, span) {
                    self.alias_scheme(id, decl.span);
                }
                return;
            }
            TomeItem::Vessel(decl) => {
                if let Some(id) = self.declaration(&decl.name, span).filter(|_| decl.mutable) {
                    self.mutable_globals.insert(id.0);
                }
                let ty = match &decl.ty {
                    Some(ty) => self.annotation(ty, decl.span),
                    None => Some(self.solver.fresh()),
                };
                (&decl.name, ty)
            }
            TomeItem::Fossil(decl) => (&decl.name, self.annotation(&decl.ty, decl.span)),
            _ => return,
        };
        if let (Some(id), Some(ty)) = (self.declarations.get(&(site(span), name.as_str())), ty) {
            self.globals.insert(id.0, ty);
        }
    }

    fn signature(&mut self, rite: &RiteDecl, span: Span) -> Option<Ty> {
        let owner = self.declaration(&rite.name, span)?;
        if rite.generics.iter().any(|param| param.bound.is_some()) {
            return self.defer(span);
        }
        if !rite.generics.is_empty() {
            self.generic_names.insert(
                owner.0,
                rite.generics
                    .iter()
                    .map(|param| param.name.clone())
                    .collect(),
            );
        }
        self.active_generic_owner = Some(owner);
        let params = rite
            .params
            .iter()
            .map(|param| self.annotation(&param.ty, param.span))
            .collect::<Option<Vec<_>>>();
        let ret = match &rite.ret {
            Some(ret) => self.annotation(ret, rite.span),
            None => Some(Ty::Void),
        };
        self.active_generic_owner = None;
        let (params, ret) = params.zip(ret)?;
        Some(Ty::Function(params, Box::new(ret)))
    }

    fn declaration(&self, name: &str, span: Span) -> Option<SymbolId> {
        self.declarations.get(&(site(span), name)).copied()
    }

    fn global(&self, name: &str, span: Span) -> Option<Ty> {
        let id = self.declaration(name, span)?;
        self.globals.get(&id.0).cloned()
    }

    fn item(&mut self, item: &TomeItem, span: Span) {
        match item {
            TomeItem::Expose(inner) => self.item(&inner.node, span),
            TomeItem::Rite(rite) => self.rite(rite, span),
            TomeItem::Vessel(decl) => {
                if let Some(init) = &decl.init {
                    let actual = self.expr(init, decl.span, None);
                    let expected = self.global(&decl.name, span);
                    self.check_pair(expected.as_ref(), actual.as_ref(), decl.span, None);
                }
            }
            TomeItem::Fossil(decl) => {
                let actual = self.expr(&decl.value, decl.span, None);
                let expected = self.global(&decl.name, span);
                self.check_pair(expected.as_ref(), actual.as_ref(), decl.span, None);
            }
            TomeItem::Tissue(_) | TomeItem::TypeAlias(_) | TomeItem::GraftStmt(_) => {}
            _ => self.deferred.push(span),
        }
    }

    fn rite(&mut self, rite: &RiteDecl, span: Span) {
        let Some(Ty::Function(params, ret)) = self.global(&rite.name, span) else {
            self.deferred.push(span);
            return;
        };
        self.active_generic_owner = self.declaration(&rite.name, span);
        self.locals.push(BTreeMap::new());
        for (param, ty) in rite.params.iter().zip(params) {
            self.bind(
                &param.name,
                Some(&ty),
                param.span,
                BindingMode::Monomorphic,
                false,
            );
        }
        if let Some(body) = &rite.body {
            let before = (self.deferred.len(), self.lesions.len());
            let fallthrough = self.block(body, Some(&ret));
            if before == (self.deferred.len(), self.lesions.len()) && fallthrough != Some(Ty::Never)
            {
                self.check_pair(Some(&ret), fallthrough.as_ref(), body.span, None);
            }
        }
        self.locals.pop();
        self.active_generic_owner = None;
    }

    fn block(&mut self, block: &Block, ret: Option<&Ty>) -> Option<Ty> {
        self.locals.push(BTreeMap::new());
        let mut falls_through = true;
        for stmt in &block.stmts {
            falls_through &= self.statement(&stmt.node, stmt.span, ret);
        }
        let tail = match &block.tail {
            Some(expr) => self.expr(&expr.node, expr.span, ret),
            None => Some(Ty::Void),
        };
        self.locals.pop();
        if falls_through {
            tail
        } else {
            Some(Ty::Never)
        }
    }

    fn statement(&mut self, stmt: &Stmt, span: Span, ret: Option<&Ty>) -> bool {
        match stmt {
            Stmt::Let(decl) => self.vessel(decl, ret),
            Stmt::Fossil(decl) => {
                let expected = self.annotation(&decl.ty, decl.span);
                let actual = self.expr(&decl.value, decl.span, ret);
                self.check_pair(expected.as_ref(), actual.as_ref(), decl.span, None);
                self.bind(
                    &decl.name,
                    expected.as_ref(),
                    decl.span,
                    binding_mode(false, Some(&decl.value)),
                    false,
                );
            }
            Stmt::Return(value) => {
                let actual = match value {
                    Some(expr) => self.expr(expr, span, ret),
                    None => Some(Ty::Void),
                };
                if actual != Some(Ty::Never) {
                    self.check_pair(ret, actual.as_ref(), span, None);
                }
                return false;
            }
            Stmt::Expr(expr) => {
                return self.expr(expr, span, ret) != Some(Ty::Never);
            }
            Stmt::While(node) => {
                let ty = self.expr(&node.condition, span, ret);
                self.check_pair(Some(&Ty::Bool), ty.as_ref(), span, None);
                self.block(&node.body, ret);
            }
            Stmt::If(node) => return self.if_value(node, span, ret, false) != Some(Ty::Never),
            Stmt::Match(node) => {
                return self.match_value(node, span, ret, false) != Some(Ty::Never)
            }
            Stmt::For(node) => {
                let iterable = self.expr(&node.iterable, span, ret);
                let item = iterable.and_then(|ty| self.iteration_item(&ty, span));
                self.locals.push(BTreeMap::new());
                self.bind(
                    &node.binding,
                    item.as_ref(),
                    node.body.span,
                    BindingMode::Monomorphic,
                    false,
                );
                self.block(&node.body, ret);
                self.locals.pop();
            }
            Stmt::Continue | Stmt::Break(None) => return false,
            Stmt::Break(Some(_)) => self.deferred.push(span),
        }
        true
    }

    fn if_value(&mut self, node: &IfExpr, span: Span, ret: Option<&Ty>, used: bool) -> Option<Ty> {
        let condition = self.expr(&node.condition, span, ret);
        let condition_valid = self.check_pair(Some(&Ty::Bool), condition.as_ref(), span, None);
        let then = self.block(&node.then_block, ret);
        let otherwise = match node.else_branch.as_deref() {
            Some(Expr::If(branch)) => self.if_value(branch, span, ret, used),
            Some(branch) => self.expr(branch, span, ret),
            None => Some(Ty::Void),
        };
        let (then, otherwise) = then.zip(otherwise)?;
        match (then, otherwise) {
            (Ty::Never, Ty::Never) => Some(Ty::Never),
            _ if !used => Some(Ty::Void),
            _ if !condition_valid => None,
            (Ty::Never, other) | (other, Ty::Never) => Some(other),
            (then, otherwise) => self
                .check_pair(Some(&then), Some(&otherwise), span, None)
                .then_some(then),
        }
    }

    fn closure(&mut self, params: &[Param], block: &Block) -> Option<Ty> {
        let types = params
            .iter()
            .map(|param| self.annotation(&param.ty, param.span))
            .collect::<Option<Vec<_>>>()?;
        let ret = self.solver.fresh();
        self.locals.push(BTreeMap::new());
        for (param, ty) in params.iter().zip(&types) {
            self.bind(
                &param.name,
                Some(ty),
                param.span,
                BindingMode::Monomorphic,
                false,
            );
        }
        let tail = self.block(block, Some(&ret));
        self.locals.pop();
        let tail = tail?;
        if tail != Ty::Never && !self.check_pair(Some(&ret), Some(&tail), block.span, None) {
            return None;
        }
        Some(Ty::Function(types, Box::new(ret)))
    }

    fn vessel(&mut self, decl: &VesselDecl, ret: Option<&Ty>) {
        let expected = decl
            .ty
            .as_ref()
            .and_then(|ty| self.annotation(ty, decl.span));
        let actual = decl
            .init
            .as_ref()
            .and_then(|expr| self.expr(expr, decl.span, ret));
        self.check_pair(expected.as_ref(), actual.as_ref(), decl.span, None);
        let ty = expected.or(actual);
        if ty.is_none() && decl.ty.is_none() && decl.init.is_none() {
            self.deferred.push(decl.span);
        }
        self.bind(
            &decl.name,
            ty.as_ref(),
            decl.span,
            binding_mode(decl.mutable, decl.init.as_ref()),
            decl.mutable,
        );
    }

    fn bind(&mut self, name: &str, ty: Option<&Ty>, span: Span, mode: BindingMode, mutable: bool) {
        if let Some(ty) = ty {
            self.local_types
                .entry(site(span))
                .or_default()
                .insert(name.into(), ty.clone());
        }
        let scheme = ty.map(|ty| {
            let environment = if mode == BindingMode::Generalizable {
                self.locals
                    .iter()
                    .flat_map(|frame| frame.values())
                    .filter_map(|local| local.scheme.as_ref().map(|scheme| scheme.body().clone()))
                    .chain(self.globals.values().cloned())
                    .collect()
            } else {
                Vec::new()
            };
            self.solver.generalize(ty, &environment, mode)
        });
        self.locals.last_mut().expect("local frame exists").insert(
            name.into(),
            Local {
                scheme,
                span,
                mutable,
            },
        );
    }

    fn annotation(&mut self, ty: &Type, span: Span) -> Option<Ty> {
        match ty {
            Type::Named { path, args } => self.named_type(path, args, span),
            Type::Ref { mutable, inner } => Some(Ty::Ref {
                mutable: *mutable,
                inner: Box::new(self.annotation(inner, span)?),
            }),
            Type::Owned(inner) => Some(Ty::Owned(Box::new(self.annotation(inner, span)?))),
            Type::Slice(inner) => Some(Ty::Slice(Box::new(self.annotation(inner, span)?))),
            Type::Array(inner, size) => {
                let Some(Expr::Int(size)) = size.as_deref() else {
                    return self.defer(span);
                };
                let Ok(size) = u64::try_from(*size) else {
                    return self.defer(span);
                };
                Some(Ty::Array(Box::new(self.annotation(inner, span)?), size))
            }
            Type::Fn { params, ret } => {
                let params = params
                    .iter()
                    .map(|ty| self.annotation(ty, span))
                    .collect::<Option<Vec<_>>>()?;
                let ret = match ret {
                    Some(ty) => self.annotation(ty, span)?,
                    None => Ty::Void,
                };
                Some(Ty::Function(params, Box::new(ret)))
            }
            Type::Tuple(items) => Some(Ty::Tuple(
                items
                    .iter()
                    .map(|ty| self.annotation(ty, span))
                    .collect::<Option<Vec<_>>>()?,
            )),
            Type::Unit => Some(Ty::Tuple(Vec::new())),
        }
    }

    fn named_type(&mut self, path: &[String], args: &[Type], span: Span) -> Option<Ty> {
        if let (Some(owner), [name]) = (self.active_generic_owner, path) {
            if self
                .generic_names
                .get(&owner.0)
                .is_some_and(|names| names.contains(name))
            {
                return if args.is_empty() {
                    Some(Ty::Parameter {
                        owner,
                        name: name.clone(),
                    })
                } else {
                    self.defer(span)
                };
            }
        }
        match self.target(path, span) {
            Some(Target::Builtin("Option")) => match args {
                [] => Some(Ty::Option(Box::new(self.solver.fresh()))),
                [inner] => Some(Ty::Option(Box::new(self.annotation(inner, span)?))),
                _ => self.defer(span),
            },
            Some(Target::Builtin("Result")) => match args {
                [] => Some(Ty::Result(
                    Box::new(self.solver.fresh()),
                    Box::new(self.solver.fresh()),
                )),
                [inner, error] => Some(Ty::Result(
                    Box::new(self.annotation(inner, span)?),
                    Box::new(self.annotation(error, span)?),
                )),
                _ => self.defer(span),
            },
            Some(Target::Builtin("pulse")) if args.len() == 1 => {
                Some(Ty::Pulse(Box::new(self.annotation(&args[0], span)?)))
            }
            Some(Target::Builtin("Vec")) if args.len() == 1 => {
                Some(Ty::Vec(Box::new(self.annotation(&args[0], span)?)))
            }
            Some(Target::Builtin(name)) if args.is_empty() => {
                primitive(name).or_else(|| self.defer(span))
            }
            Some(Target::Symbol(id)) if self.aliases.contains_key(&id.0) => {
                self.expand_alias(id, args, span)
            }
            Some(Target::Symbol(id)) if self.records.contains_key(&id.0) => {
                self.record_type(id, args, span)
            }
            _ => self.defer(span),
        }
    }

    fn expr(&mut self, expr: &Expr, span: Span, ret: Option<&Ty>) -> Option<Ty> {
        match expr {
            Expr::Int(_) => Some(Ty::Int),
            Expr::Float(_) => Some(Ty::Float),
            Expr::Bool(_) => Some(Ty::Bool),
            Expr::Char(_) => Some(Ty::Char),
            Expr::Str(_) => Some(Ty::Str),
            Expr::Color(_) => Some(Ty::Color),
            Expr::Length(..) => Some(Ty::Length),
            Expr::Duration(..) => Some(Ty::Duration),
            Expr::Ident(name) => self
                .value(std::slice::from_ref(name), span)
                .map(|(ty, _)| ty),
            Expr::Path(path) => self.value(path, span).map(|(ty, _)| ty),
            Expr::Tuple(items) => Some(Ty::Tuple(
                items
                    .iter()
                    .map(|item| self.expr(item, span, ret))
                    .collect::<Option<Vec<_>>>()?,
            )),
            Expr::Array(items) => {
                let element = self.solver.fresh();
                let mut complete = true;
                for item in items {
                    let ty = self.expr(item, span, ret);
                    complete &= ty.is_some();
                    self.check_pair(Some(&element), ty.as_ref(), span, None);
                }
                complete.then_some(Ty::Array(Box::new(element), items.len() as u64))
            }
            Expr::Call(callee, args) => self.call(callee, args, span, ret),
            Expr::Unary(op, value) => self.unary(*op, value, span, ret),
            Expr::Binary(op, left, right) => self.binary(*op, left, right, span, ret),
            Expr::Range(start, end, _) => self.range(start, end, span, ret),
            Expr::Index(base, index) => self.index(base, index, span, ret),
            Expr::Struct(name, fields) => self.construct_record(name, fields, span, ret),
            Expr::Field(base, name) => self.field(base, name, span, ret),
            Expr::Block(block) => self.block(block, ret),
            Expr::If(node) => self.if_value(node, span, ret, true),
            Expr::Closure(params, body) => self.closure(params, body),
            Expr::Match(node) => self.match_value(node, span, ret, true),
            Expr::Try(value) => self.propagate(value, span, ret),
            Expr::Return(value) => {
                let actual = self.expr(value, span, ret);
                self.check_pair(ret, actual.as_ref(), span, None);
                Some(Ty::Never)
            }
            _ => self.defer(span),
        }
    }

    fn value(&mut self, path: &[String], span: Span) -> Option<(Ty, Option<Span>)> {
        if let [name] = path {
            if let Some(local) = self.locals.iter().rev().find_map(|frame| frame.get(name)) {
                return local
                    .scheme
                    .as_ref()
                    .map(|scheme| (self.solver.instantiate(scheme), Some(local.span)));
            }
        }
        match self.target(path, span) {
            Some(Target::Symbol(id)) => {
                let Some(ty) = self.globals.get(&id.0) else {
                    return self.defer(span);
                };
                let ty = if let Some(names) = self.generic_names.get(&id.0) {
                    let replacements = names
                        .iter()
                        .map(|name| (name.as_str(), self.solver.fresh()))
                        .collect();
                    specialize(ty, id, &replacements)
                } else {
                    ty.clone()
                };
                Some((ty, Some(self.definitions[id.0].span)))
            }
            Some(Target::Builtin(name @ ("Some" | "None" | "Ok" | "Err"))) => {
                Some((self.variant_value(name), None))
            }
            Some(Target::Builtin("println" | "eprintln" | "print")) => {
                // Display bounds are checked once graft constraints are available.
                let item = self.solver.fresh();
                Some((Ty::Function(vec![item], Box::new(Ty::Void)), None))
            }
            Some(Target::Builtin("read_to_string")) => {
                let output = Ty::Result(Box::new(Ty::Str), Box::new(Ty::Str));
                Some((Ty::Function(vec![Ty::Str], Box::new(output)), None))
            }
            Some(Target::Builtin("write")) => {
                let output = Ty::Result(Box::new(Ty::Void), Box::new(Ty::Str));
                Some((Ty::Function(vec![Ty::Str, Ty::Str], Box::new(output)), None))
            }
            Some(Target::Builtin("Vec::new")) => {
                let item = self.solver.fresh();
                Some((
                    Ty::Function(vec![], Box::new(Ty::Vec(Box::new(item)))),
                    None,
                ))
            }
            Some(Target::Builtin("pulse")) => {
                let item = self.solver.fresh();
                Some((
                    Ty::Function(vec![item.clone()], Box::new(Ty::Pulse(Box::new(item)))),
                    None,
                ))
            }
            _ => self.defer(span),
        }
    }

    fn call(&mut self, callee: &Expr, args: &[Expr], span: Span, ret: Option<&Ty>) -> Option<Ty> {
        let callable = match callee {
            Expr::Ident(name) => self.value(std::slice::from_ref(name), span),
            Expr::Path(path) => self.value(path, span),
            _ => self.expr(callee, span, ret).map(|ty| (ty, None)),
        };
        let params = args
            .iter()
            .map(|arg| self.expr(arg, span, ret))
            .collect::<Option<Vec<_>>>();
        let ((callable, origin), params) = callable.zip(params)?;
        let result = self.solver.fresh();
        let success = if let Ty::Function(expected, _) = self.solver.normalize(&callable) {
            let mut actual = params;
            for (expected, actual) in expected.iter().zip(&mut actual) {
                if let Some(coerced) = self.coerce_borrow(expected, actual) {
                    *actual = coerced;
                }
            }
            let call = Ty::Function(actual, Box::new(result.clone()));
            self.check_pair(Some(&callable), Some(&call), span, origin)
        } else {
            let call = Ty::Function(params, Box::new(result.clone()));
            self.check_pair(Some(&call), Some(&callable), span, origin)
        };
        success.then_some(result)
    }

    fn coerce_borrow(&self, expected: &Ty, found: &Ty) -> Option<Ty> {
        let (
            Ty::Ref {
                mutable: needed,
                inner: expected_inner,
            },
            Ty::Ref {
                mutable,
                inner: found_inner,
            },
        ) = (expected, found)
        else {
            return None;
        };
        if needed != mutable {
            return None;
        }
        let expected = self.solver.normalize(expected_inner);
        let found = self.solver.normalize(found_inner);
        let inner = match (expected, found) {
            (Ty::Slice(_), Ty::Array(element, _)) => Box::new(Ty::Slice(element)),
            (expected, Ty::Owned(inner))
                if !matches!(expected, Ty::Owned(_) | Ty::Var(_) | Ty::Parameter { .. }) =>
            {
                inner
            }
            _ => return None,
        };
        Some(Ty::Ref {
            mutable: *mutable,
            inner,
        })
    }

    fn check_pair(
        &mut self,
        expected: Option<&Ty>,
        found: Option<&Ty>,
        span: Span,
        origin: Option<Span>,
    ) -> bool {
        let Some((expected, found)) = expected.zip(found) else {
            return false;
        };
        let coerced = self.coerce_borrow(expected, found);
        let Err(error) = self
            .solver
            .unify(expected, coerced.as_ref().unwrap_or(found))
        else {
            return true;
        };
        let (message, prognosis) = match error {
            TypeError::Mismatch { expected, found } => (
                format!("mismatched tissue: expected `{expected}`, found `{found}`"),
                Some(format!("provide a value of tissue `{expected}`")),
            ),
            TypeError::Infinite { inside, .. } => (
                format!("cannot infer a finite tissue for `{inside}`"),
                Some("rewrite the constraint to break the recursive type".into()),
            ),
        };
        self.type_error(span, message, origin);
        if let Some(lesion) = self.lesions.last_mut() {
            lesion.prognosis = prognosis;
        }
        false
    }

    fn type_error(&mut self, span: Span, message: String, origin: Option<Span>) {
        self.lesions.push(Lesion {
            severity: Severity::Error,
            code: "E201".into(),
            span,
            message,
            cause: None,
            reckoning: origin.into_iter().collect(),
            prognosis: None,
        });
    }
}

fn specialize(ty: &Ty, owner: SymbolId, replacements: &BTreeMap<&str, Ty>) -> Ty {
    if let Ty::Parameter {
        owner: declaring,
        name,
    } = ty
    {
        if *declaring == owner {
            return replacements
                .get(name.as_str())
                .cloned()
                .unwrap_or_else(|| ty.clone());
        }
    }
    ty.map_children(|child| specialize(child, owner, replacements))
}

fn primitive(name: &str) -> Option<Ty> {
    Some(match name {
        "int" => Ty::Int,
        "float" => Ty::Float,
        "bool" => Ty::Bool,
        "char" => Ty::Char,
        "str" => Ty::Str,
        "void" => Ty::Void,
        "never" => Ty::Never,
        "color" => Ty::Color,
        "length" => Ty::Length,
        "duration" => Ty::Duration,
        "text_style" => Ty::TextStyle,
        _ => return None,
    })
}

fn binding_mode(mutable: bool, value: Option<&Expr>) -> BindingMode {
    if !mutable && value.is_some_and(non_expansive) {
        BindingMode::Generalizable
    } else {
        BindingMode::Monomorphic
    }
}

fn non_expansive(expr: &Expr) -> bool {
    match expr {
        Expr::Ident(_)
        | Expr::Path(_)
        | Expr::Int(_)
        | Expr::Float(_)
        | Expr::Bool(_)
        | Expr::Char(_)
        | Expr::Str(_)
        | Expr::Color(_)
        | Expr::Length(..)
        | Expr::Duration(..) => true,
        Expr::Tuple(items) | Expr::Array(items) => items.iter().all(non_expansive),
        _ => false,
    }
}
