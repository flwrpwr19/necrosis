//! Lexical lookup and AST traversal within one tome.

mod design_tokens;

use std::collections::{BTreeMap, BTreeSet};

use necrosis_diags::{FileId, Span};
use necrosis_syntax::{
    interpolation_paths, Block, Expr, FossilDecl, GenericParam, IfExpr, MatchExpr, Param, Pattern,
    RiteDecl, Stmt, SurfaceBody, SurfaceItem, Tome, TomeItem, Type, VesselDecl,
};

use crate::query::SymbolKind;
use crate::resolve::{builtin_member, member, missing, Reference, Resolved, Tables, Target};

#[derive(Default)]
struct Frame {
    active: BTreeMap<String, Target>,
    pending: BTreeMap<String, Vec<Span>>,
    builtins: &'static [&'static str],
    generics: BTreeSet<String>,
}

pub(crate) struct Scope<'a> {
    file: FileId,
    tables: &'a Tables,
    result: &'a mut Resolved,
    frames: Vec<Frame>,
    initializer: Option<u32>,
}

impl<'a> Scope<'a> {
    pub(crate) fn new(file: FileId, tables: &'a Tables, result: &'a mut Resolved) -> Self {
        Self {
            file,
            tables,
            result,
            frames: Vec::new(),
            initializer: None,
        }
    }

    fn nested(&mut self, visit: impl FnOnce(&mut Self)) {
        self.nested_with_builtins(&[], visit);
    }

    fn nested_with_builtins(
        &mut self,
        builtins: &'static [&'static str],
        visit: impl FnOnce(&mut Self),
    ) {
        self.frames.push(Frame {
            builtins,
            ..Frame::default()
        });
        visit(self);
        self.frames.pop();
    }

    fn bind(&mut self, name: &str, span: Span) {
        let target = self.result.define(name, span, None);
        self.frames
            .last_mut()
            .expect("bindings belong to a lexical frame")
            .active
            .insert(name.into(), target);
    }

    fn early(&mut self, name: &str, site: Span, declaration: Span) {
        self.result.lesion(
            "E103",
            site,
            format!("name `{name}` is used before its declaration"),
            vec![declaration],
        );
    }

    fn lookup(&mut self, path: &[String], span: Span) {
        self.lookup_with_fallback(path, span, None);
    }

    fn lookup_with_fallback(
        &mut self,
        path: &[String],
        span: Span,
        fallback: Option<Target>,
    ) -> Option<Target> {
        let (first, rest) = path.split_first()?;
        let local = self
            .frames
            .iter()
            .rev()
            .find_map(|frame| frame.active.get(first).copied());
        let module = self.tables[&self.file.0].get(first);
        let target = if let Some(target) = local {
            target
        } else if let Some(binding) = module {
            if let (Some(cutoff), Target::Symbol(id)) = (self.initializer, binding.target) {
                let definition = &self.result.definitions[id.0];
                if definition.span.file == self.file
                    && definition.span.start >= cutoff
                    && matches!(
                        definition.kind,
                        Some(SymbolKind::Vessel | SymbolKind::Fossil)
                    )
                {
                    self.early(first, span, definition.span);
                    return None;
                }
            }
            binding.target
        } else if let Some(declaration) = self.frames.iter().rev().find_map(|frame| {
            frame
                .pending
                .get(first)
                .and_then(|declarations| declarations.last())
                .copied()
        }) {
            self.early(first, span, declaration);
            return None;
        } else if let Some(builtin) = self.builtin(first).or(fallback) {
            builtin
        } else {
            missing(self.result, path, span, None);
            return None;
        };

        let target = rest.iter().try_fold(target, |target, part| {
            member(self.tables, self.result, target, part)
        });
        match target {
            Ok(target) => {
                self.result.references.push(Reference {
                    path: path.to_vec(),
                    span,
                    target,
                });
                Some(target)
            }
            Err(private) => {
                missing(self.result, path, span, private);
                None
            }
        }
    }

    fn builtin(&self, name: &str) -> Option<Target> {
        self.frames
            .iter()
            .rev()
            .flat_map(|frame| frame.builtins.iter().copied())
            .find(|builtin| *builtin == name)
            .map(Target::Builtin)
            .or_else(|| {
                if name == "io" {
                    if let Some(&file) = self.result.bundled_std.get(name) {
                        return Some(Target::Module(file));
                    }
                }
                prelude(name)
            })
    }

    fn name(&mut self, name: &str, span: Span) {
        self.lookup(&[name.into()], span);
    }

    pub(crate) fn walk(&mut self, tome: &Tome) {
        for item in &tome.items {
            self.item(&item.node, item.span);
        }
    }

    fn item(&mut self, item: &TomeItem, outer: Span) {
        match item {
            TomeItem::Expose(item) => self.item(&item.node, outer),
            TomeItem::Rite(rite) | TomeItem::Culture(rite) | TomeItem::ExternC(rite) => {
                self.rite(rite);
            }
            TomeItem::Tissue(decl) => self.nested(|scope| {
                scope.generics(&decl.generics, decl.span);
                for field in &decl.fields {
                    scope.ty(&field.ty, field.span);
                }
            }),
            TomeItem::Enum(decl) => self.nested(|scope| {
                scope.generics(&decl.generics, decl.span);
                for variant in &decl.variants {
                    for ty in &variant.payload {
                        scope.ty(ty, variant.span);
                    }
                }
            }),
            TomeItem::DeriveCopy(ty) => self.ty(ty, outer),
            TomeItem::TypeAlias(decl) => self.nested(|scope| {
                scope.generics(&decl.generics, decl.span);
                scope.ty(&decl.ty, decl.span);
            }),
            TomeItem::Graft(decl) => self.nested(|scope| {
                scope.generics(&decl.generics, decl.span);
                for name in &decl.associated_types {
                    scope.bind(name, decl.span);
                }
                for item in &decl.items {
                    scope.nested(|scope| {
                        scope.signature(&item.params, item.ret.as_ref(), item.span);
                    });
                }
            }),
            TomeItem::Impl(decl) => self.nested(|scope| {
                scope.generics(&decl.generics, decl.span);
                scope.ty(&decl.ty, decl.span);
                if let Some(graft) = &decl.graft {
                    scope.ty(graft, decl.span);
                }
                for associated in &decl.associated_types {
                    scope.ty(&associated.ty, associated.span);
                }
                for associated in &decl.associated_types {
                    scope.bind(&associated.name, associated.span);
                }
                for rite in &decl.rites {
                    scope.rite(rite);
                }
            }),
            TomeItem::Vessel(decl) => {
                self.initializer = Some(outer.start);
                self.vessel(decl);
                self.initializer = None;
            }
            TomeItem::Fossil(decl) => {
                self.initializer = Some(outer.start);
                self.fossil(decl);
                self.initializer = None;
            }
            TomeItem::Token(decl) => {
                self.ty(&decl.ty, decl.span);
                self.expr(&decl.value, decl.span);
                for variant in &decl.variants {
                    self.expr(&variant.value, variant.span);
                }
            }
            TomeItem::Surface(decl) => self.nested(|scope| {
                scope.signature(&decl.params, None, decl.span);
                scope.surface(&decl.body);
            }),
            TomeItem::GraftStmt(_) => {}
        }
    }

    fn generics(&mut self, params: &[GenericParam], span: Span) {
        for param in params {
            self.bind(&param.name, span);
            self.frames
                .last_mut()
                .expect("generic scope")
                .generics
                .insert(param.name.clone());
        }
        for param in params {
            if let Some(bound) = &param.bound {
                self.ty(bound, span);
            }
        }
    }

    fn signature(&mut self, params: &[Param], ret: Option<&Type>, span: Span) {
        for param in params {
            self.ty(&param.ty, param.span);
        }
        if let Some(ret) = ret {
            self.ty(ret, span);
        }
        for param in params {
            self.bind(&param.name, param.span);
        }
    }

    fn rite(&mut self, rite: &RiteDecl) {
        self.nested(|scope| {
            scope.generics(&rite.generics, rite.span);
            scope.signature(&rite.params, rite.ret.as_ref(), rite.span);
            if let Some(body) = &rite.body {
                scope.block(body);
            }
        });
    }

    fn ty(&mut self, ty: &Type, span: Span) {
        match ty {
            Type::Named { path, args } => {
                if let Some(target) = self.generic_projection(path) {
                    self.result.references.push(Reference {
                        path: path.clone(),
                        span,
                        target,
                    });
                } else {
                    self.lookup(path, span);
                }
                for arg in args {
                    self.ty(arg, span);
                }
            }
            Type::Ref { inner, .. }
            | Type::RegionRef { inner, .. }
            | Type::Owned(inner)
            | Type::Slice(inner) => {
                self.ty(inner, span);
            }
            Type::Array(inner, size) => {
                self.ty(inner, span);
                if let Some(size) = size {
                    self.expr(size, span);
                }
            }
            Type::Fn { params, ret } => {
                for param in params {
                    self.ty(param, span);
                }
                if let Some(ret) = ret {
                    self.ty(ret, span);
                }
            }
            Type::Tuple(types) => {
                for ty in types {
                    self.ty(ty, span);
                }
            }
            Type::Unit => {}
        }
    }

    fn generic_projection(&self, path: &[String]) -> Option<Target> {
        let [base, _] = path else { return None };
        self.frames
            .iter()
            .rev()
            .find_map(|frame| {
                frame
                    .active
                    .get(base)
                    .map(|target| frame.generics.contains(base).then_some(*target))
            })
            .flatten()
    }

    fn vessel(&mut self, decl: &VesselDecl) {
        if let Some(ty) = &decl.ty {
            self.ty(ty, decl.span);
        }
        if let Some(init) = &decl.init {
            self.expr(init, decl.span);
        }
    }

    fn fossil(&mut self, decl: &FossilDecl) {
        self.ty(&decl.ty, decl.span);
        self.expr(&decl.value, decl.span);
    }

    fn block(&mut self, block: &Block) {
        self.nested(|scope| {
            let frame = scope.frames.last_mut().expect("block has a frame");
            for stmt in block.stmts.iter().rev() {
                for (name, span) in local_declarations(&stmt.node) {
                    frame.pending.entry(name.into()).or_default().push(span);
                }
            }
            for stmt in &block.stmts {
                scope.stmt(&stmt.node, stmt.span);
                for (name, span) in local_declarations(&stmt.node) {
                    if let Some(pending) = scope
                        .frames
                        .last_mut()
                        .and_then(|frame| frame.pending.get_mut(name))
                    {
                        pending.pop();
                    }
                    scope.bind(name, span);
                }
            }
            if let Some(tail) = &block.tail {
                scope.expr(&tail.node, tail.span);
            }
        });
    }

    fn stmt(&mut self, stmt: &Stmt, span: Span) {
        match stmt {
            Stmt::Let(decl) => self.vessel(decl),
            Stmt::Unpack(decl) => {
                if let Some(ty) = &decl.ty {
                    self.ty(ty, decl.span);
                }
                self.expr(&decl.init, decl.span);
            }
            Stmt::Fossil(decl) => self.fossil(decl),
            Stmt::Return(value) | Stmt::Break(value) => {
                if let Some(value) = value {
                    self.expr(value, span);
                }
            }
            Stmt::If(node) => self.if_expr(node, span),
            Stmt::While(node) => {
                self.expr(&node.condition, span);
                self.block(&node.body);
            }
            Stmt::For(node) => {
                self.expr(&node.iterable, span);
                self.nested(|scope| {
                    scope.bind(&node.binding, node.body.span);
                    scope.block(&node.body);
                });
            }
            Stmt::Match(node) => self.match_expr(node, span),
            Stmt::Expr(expr) => self.expr(expr, span),
            Stmt::Continue => {}
        }
    }

    fn if_expr(&mut self, node: &IfExpr, span: Span) {
        self.expr(&node.condition, span);
        self.block(&node.then_block);
        if let Some(otherwise) = &node.else_branch {
            self.expr(otherwise, span);
        }
    }

    fn match_expr(&mut self, node: &MatchExpr, span: Span) {
        self.expr(&node.scrutinee, span);
        for arm in &node.arms {
            self.nested(|scope| {
                scope.pattern(&arm.pattern, arm.span);
                scope.expr(&arm.body, arm.span);
            });
        }
    }

    fn is_imported_variant(&self, name: &str) -> bool {
        let shadowed = self
            .frames
            .iter()
            .any(|frame| frame.active.contains_key(name));
        !shadowed
            && self.tables[&self.file.0].get(name).is_some_and(|binding| {
                matches!(
                    binding.target,
                    Target::Variant { .. } | Target::Builtin("None")
                )
            })
    }

    fn pattern(&mut self, node: &Pattern, span: Span) {
        match node {
            Pattern::Ident(name) if name == "None" || self.is_imported_variant(name) => {
                self.name(name, span);
            }
            Pattern::Ident(name) | Pattern::Binding(name) => self.bind(name, span),
            Pattern::Literal(value) => self.expr(value, span),
            Pattern::Variant(path, children) => {
                self.lookup(path, span);
                for child in children {
                    self.pattern(child, span);
                }
            }
            Pattern::Tuple(children) => {
                for child in children {
                    self.pattern(child, span);
                }
            }
            Pattern::Struct(path, fields) => {
                self.lookup(path, span);
                for (_, value) in fields {
                    self.pattern(value, span);
                }
            }
            Pattern::Wildcard => {}
        }
    }

    fn expr(&mut self, node: &Expr, span: Span) {
        if let Expr::Call(callee, _) = node {
            if matches!(callee.as_ref(), Expr::Ident(name) if name == "ambient") {
                // The argument names a provider, not a lexical vessel.
                self.expr(callee, span);
                return;
            }
        }
        if let Expr::Field(..) = node {
            if let Some(name) = node.design_token_name() {
                self.design_token(&name, span);
                return;
            }
        }
        match node {
            Expr::Ident(name) => self.name(name, span),
            Expr::Path(path) => self.lookup(path, span),
            Expr::Binary(_, left, right)
            | Expr::Index(left, right)
            | Expr::Range(left, right, _) => {
                self.expr(left, span);
                self.expr(right, span);
            }
            Expr::Unary(_, value)
            | Expr::Field(value, _)
            | Expr::Try(value)
            | Expr::NamedArgument(_, value)
            | Expr::Return(value) => self.expr(value, span),
            Expr::Call(callee, args) | Expr::Method(callee, _, args) => {
                self.expr(callee, span);
                for arg in args {
                    self.expr(arg, span);
                }
            }
            Expr::Array(items) | Expr::Tuple(items) => {
                for item in items {
                    self.expr(item, span);
                }
            }
            Expr::Struct(name, fields) => {
                self.name(name, span);
                for (_, value) in fields {
                    self.expr(value, span);
                }
            }
            Expr::Record(fields) => {
                for (_, value) in fields {
                    self.expr(value, span);
                }
            }
            Expr::Match(node) => self.match_expr(node, span),
            Expr::If(node) => self.if_expr(node, span),
            Expr::Block(block) => self.block(block),
            Expr::Closure(params, block) => self.nested(|scope| {
                scope.signature(params, None, span);
                scope.block(block);
            }),
            Expr::Int(_)
            | Expr::Float(_)
            | Expr::Str(_)
            | Expr::Char(_)
            | Expr::Bool(_)
            | Expr::Color(_)
            | Expr::Length(..)
            | Expr::Duration(..)
            | Expr::Underscore => {}
        }
    }

    fn surface(&mut self, body: &SurfaceBody) {
        self.nested_with_builtins(&["ambient"], |scope| {
            for item in &body.items {
                match &item.node {
                    SurfaceItem::Property(prop) => scope.expr(&prop.value, item.span),
                    SurfaceItem::Element(el) => {
                        let target = scope.lookup_with_fallback(
                            std::slice::from_ref(&el.name),
                            item.span,
                            builtin_member("ui", &el.name),
                        );
                        for arg in &el.args {
                            scope.expr(arg, item.span);
                        }
                        if matches!(
                            target,
                            Some(Target::Builtin("Text" | "Heading" | "Paragraph" | "Link"))
                        ) {
                            scope.text_interpolation(&el.args, item.span);
                        }
                        if let Some(style) = &el.style {
                            scope.design_token(&style.join("."), el.span);
                        }
                        if let Some(body) = &el.body {
                            scope.surface(body);
                        }
                    }
                    SurfaceItem::Derived(decl) => {
                        scope.ty(&decl.ty, item.span);
                        scope.expr(&decl.value, item.span);
                        scope.bind(&decl.name, item.span);
                    }
                    SurfaceItem::Vessel(decl) => {
                        scope.vessel(decl);
                        scope.bind(&decl.name, item.span);
                    }
                    SurfaceItem::Ambient(node) => {
                        scope.ty(&node.ty, item.span);
                        scope.expr(&node.value, item.span);
                        scope.surface(&node.body);
                    }
                    SurfaceItem::When(node) => {
                        scope.nested_with_builtins(&["width", "height"], |scope| {
                            scope.expr(&node.condition, item.span);
                        });
                        scope.surface(&node.body);
                    }
                }
            }
        });
    }

    fn text_interpolation(&mut self, args: &[Expr], span: Span) {
        let text = args.iter().find_map(|arg| match arg {
            Expr::NamedArgument(name, value) => (name == "text").then_some(value.as_ref()),
            _ => Some(arg),
        });
        if let Some(Expr::Str(template)) = text {
            if let Ok(paths) = interpolation_paths(template) {
                let mut resolved = BTreeSet::new();
                for path in paths {
                    if resolved.insert(path[0]) {
                        self.name(path[0], span);
                    }
                }
            }
        }
    }
}

fn local_declarations(stmt: &Stmt) -> Vec<(&str, Span)> {
    match stmt {
        Stmt::Let(decl) => vec![(&decl.name, decl.span)],
        Stmt::Unpack(decl) => decl
            .pattern
            .bindings()
            .into_iter()
            .map(|name| (name, decl.span))
            .collect(),
        Stmt::Fossil(decl) => vec![(&decl.name, decl.span)],
        _ => Vec::new(),
    }
}

fn prelude(name: &str) -> Option<Target> {
    const NAMES: &[&str] = &[
        "int",
        "float",
        "bool",
        "char",
        "str",
        "void",
        "never",
        "Self",
        "Ord",
        "Eq",
        "Copy",
        "assert_eq",
        "panic",
        "pulse",
        "Result",
        "Option",
        "Ok",
        "Err",
        "Some",
        "None",
        "color",
        "length",
        "duration",
        "text_style",
        "std",
        "io",
        "token",
    ];
    NAMES
        .iter()
        .copied()
        .find(|item| *item == name)
        .map(Target::Builtin)
}
