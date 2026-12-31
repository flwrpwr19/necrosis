//! Type inference for resolved core-language declarations and expressions.

mod aliases;
mod ambient;
mod bounds;
mod collections;
mod copy;
mod design_tokens;
mod enums;
mod format;
mod grafts;
mod methods;
mod operators;
mod patterns;
mod places;
mod projections;
mod reactive;
mod records;
mod surfaces;
mod widgets;

pub use widgets::widget_properties;

use std::collections::{BTreeMap, BTreeSet};

use necrosis_diags::{Lesion, Severity, Span};
use necrosis_resolve::{Resolved, SymbolId, Target};
use necrosis_syntax::{
    Block, Expr, IfExpr, Param, Pattern, RiteDecl, Stmt, TomeItem, Type, UnpackDecl, VesselDecl,
};

use crate::{BindingMode, Scheme, Solver, Ty, TypeError};

pub use design_tokens::TextStyle;
pub use methods::complete as complete_methods;
pub use methods::MethodReceiver;
pub use reactive::{PulseDependency, PulseProjection};

/// The types inferred so far, alongside diagnostics and unsupported regions.
#[derive(Debug, Default)]
pub struct Inferred {
    symbols: BTreeMap<usize, Ty>,
    text_styles: BTreeMap<usize, TextStyle>,
    element_styles: BTreeMap<Site, SymbolId>,
    reactive_reads: BTreeMap<Site, reactive::Reads>,
    ambient_sources: BTreeMap<Site, BTreeMap<String, Vec<Span>>>,
    copy_rules: copy::Rules,
    copy_parameters: BTreeMap<usize, BTreeSet<String>>,
    records: BTreeMap<usize, records::RecordShape>,
    enum_payloads: BTreeMap<usize, Vec<Vec<Ty>>>,
    generic_names: BTreeMap<usize, Vec<String>>,
    locals: BTreeMap<Site, BTreeMap<String, Ty>>,
    unreachable_match_arms: BTreeSet<Site>,
    method_calls: BTreeMap<Site, Vec<methods::CallSite>>,
    method_targets: BTreeMap<usize, Span>,
    graft_calls: BTreeMap<usize, (SymbolId, Vec<Ty>)>,
    native_witnesses: Vec<grafts::NativeWitness>,
    method_declarations: BTreeMap<Site, Ty>,
    iterator_targets: BTreeMap<Site, Span>,
    expressions: BTreeMap<usize, Ty>,
    pub lesions: Vec<Lesion>,
    pub deferred: Vec<Span>,
}

/// The binding types needed by editor queries.
pub struct BindingTypes {
    symbols: BTreeMap<usize, Ty>,
    locals: BTreeMap<Site, BTreeMap<String, Ty>>,
}

impl BindingTypes {
    #[must_use]
    pub fn get(&self, symbol: SymbolId, name: &str, declaration: Span) -> Option<&Ty> {
        self.symbols
            .get(&symbol.0)
            .or_else(|| self.locals.get(&site(declaration))?.get(name))
    }
}

impl Inferred {
    /// Keep binding types and release inference data that the editor does not use.
    #[must_use]
    pub fn into_binding_types(self) -> BindingTypes {
        BindingTypes {
            symbols: self.symbols,
            locals: self.locals,
        }
    }

    /// Possible nearest providers of a checked ambient read at this source site.
    #[must_use]
    pub fn ambient_sources(&self, span: Span, name: &str) -> &[Span] {
        self.ambient_sources
            .get(&site(span))
            .and_then(|reads| reads.get(name))
            .map_or(&[], Vec::as_slice)
    }

    /// Direct pulse reads at a surface expression site.
    #[must_use]
    pub fn pulse_dependencies(&self, span: Span) -> &[PulseDependency] {
        self.reactive_reads
            .get(&site(span))
            .map_or(&[], |reads| &reads.pulses)
    }

    /// Derived declarations read at a surface expression site.
    #[must_use]
    pub fn derived_dependencies(&self, span: Span) -> &[Span] {
        self.reactive_reads
            .get(&site(span))
            .map_or(&[], |reads| &reads.derived)
    }

    /// Ambient provider declarations read at a surface expression site.
    #[must_use]
    pub fn ambient_dependencies(&self, span: Span) -> &[Span] {
        self.reactive_reads
            .get(&site(span))
            .map_or(&[], |reads| &reads.ambient)
    }

    /// Whether a render site may have reads the checker could not determine.
    #[must_use]
    pub fn has_opaque_reactive_reads(&self, span: Span) -> bool {
        self.reactive_reads
            .get(&site(span))
            .is_some_and(|reads| reads.opaque)
    }

    /// Expanded, checked properties for an element's style shorthand.
    #[must_use]
    pub fn element_style(&self, span: Span) -> Option<&TextStyle> {
        self.text_styles
            .get(&self.element_styles.get(&site(span))?.0)
    }

    /// Type of an expression in the AST used for this inference result.
    #[must_use]
    pub fn expression(&self, expression: &Expr) -> Option<&Ty> {
        self.expressions.get(&expression_id(expression))
    }
    /// Whether preceding match arms cover this arm.
    #[must_use]
    pub fn unreachable_match_arm(&self, span: Span) -> bool {
        self.unreachable_match_arms.contains(&site(span))
    }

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

    /// Specialized record fields in declaration order.
    #[must_use]
    pub fn fields(&self, receiver: &Ty) -> Option<Vec<(String, Ty)>> {
        let Ty::Named(id, args) = receiver else {
            return None;
        };
        self.records
            .get(&id.0)?
            .ordered(*id, self.generic_names.get(&id.0)?, args)
    }

    /// Whether the named tissue is an enum.
    #[must_use]
    pub fn is_enum(&self, receiver: &Ty) -> bool {
        matches!(receiver, Ty::Named(id, _) if self.enum_payloads.contains_key(&id.0))
    }

    /// Specialized payload types for the variant in declaration order.
    #[must_use]
    pub fn variant_payload(&self, receiver: &Ty, ordinal: usize) -> Option<Vec<Ty>> {
        let Ty::Named(id, args) = receiver else {
            return None;
        };
        let payload = self.enum_payloads.get(&id.0)?.get(ordinal)?;
        let names = self.generic_names.get(&id.0)?;
        if names.len() != args.len() {
            return None;
        }
        let replacements = names
            .iter()
            .map(String::as_str)
            .zip(args.iter().cloned())
            .collect();
        Some(
            payload
                .iter()
                .map(|ty| specialize(ty, *id, &replacements))
                .collect(),
        )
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
    check_tomes(Checker::new(resolved), resolved).finish()
}

fn check_tomes<'a>(mut checker: Checker<'a>, resolved: &'a Resolved) -> Checker<'a> {
    for (_, parsed) in &resolved.tomes {
        for item in &parsed.tome.items {
            checker.register_record(&item.node, item.span);
            checker.register_enum(&item.node, item.span);
            checker.register_alias(&item.node, item.span);
            checker.register_graft(&item.node, item.span);
        }
    }
    for (_, parsed) in &resolved.tomes {
        for item in &parsed.tome.items {
            checker.declare_graft(&item.node, item.span);
        }
    }
    for (_, parsed) in &resolved.tomes {
        for item in &parsed.tome.items {
            checker.declare(&item.node, item.span);
        }
    }
    // Method applicability and call obligations use the same structural
    // Copy rules as ownership analysis.
    checker.copy_rules = checker.derive_copy_rules(resolved);
    for (_, parsed) in &resolved.tomes {
        for item in &parsed.tome.items {
            checker.declare_methods(&item.node);
        }
    }
    checker.prepare_ambient(resolved);
    for (_, parsed) in &resolved.tomes {
        for item in &parsed.tome.items {
            checker.item(&item.node, item.span);
            if checker
                .method_probe
                .as_ref()
                .is_some_and(methods::Probe::found)
            {
                return checker;
            }
        }
    }
    checker.check_bound_obligations();
    checker.resolve_projections(true);
    checker
}

type Site = (u32, u32, u32);

fn site(span: Span) -> Site {
    (span.file.0, span.start, span.end)
}

fn expression_id(expression: &Expr) -> usize {
    std::ptr::NonNull::from(expression).as_ptr() as usize
}

struct Local {
    scheme: Option<Scheme>,
    span: Span,
    mutable: bool,
}

struct Checker<'a> {
    solver: Solver,
    globals: BTreeMap<usize, Ty>,
    text_styles: BTreeMap<usize, TextStyle>,
    element_styles: BTreeMap<Site, SymbolId>,
    surface_parameters: BTreeMap<usize, Vec<surfaces::Parameter>>,
    mutable_globals: BTreeSet<usize>,
    generic_names: BTreeMap<usize, Vec<String>>,
    copy_rules: copy::Rules,
    aliases: BTreeMap<usize, aliases::Alias>,
    alias_schemes: BTreeMap<usize, Option<Scheme>>,
    active_aliases: BTreeSet<usize>,
    enums: BTreeMap<usize, Option<Vec<enums::Variant>>>,
    records: BTreeMap<usize, records::RecordShape>,
    methods: BTreeMap<usize, BTreeMap<String, Vec<methods::Method>>>,
    grafts: BTreeMap<usize, grafts::Contract>,
    graft_headers: BTreeMap<usize, &'a necrosis_syntax::GraftDecl>,
    graft_impls: BTreeMap<Option<usize>, BTreeMap<usize, Vec<grafts::Implementation>>>,
    bounds: BTreeMap<(usize, String), bounds::Bound>,
    associated_types: BTreeMap<(Site, String), Ty>,
    obligations: Vec<bounds::Obligation>,
    projections: Vec<projections::Pending>,
    method_calls: BTreeMap<Site, Vec<methods::CallSite>>,
    method_probe: Option<methods::Probe<'a>>,
    method_targets: BTreeMap<usize, Span>,
    graft_calls: BTreeMap<usize, (SymbolId, Vec<Ty>)>,
    method_declarations: BTreeMap<Site, Ty>,
    iterator_targets: BTreeMap<Site, Span>,
    expressions: BTreeMap<usize, Ty>,
    impl_receivers: BTreeMap<Site, Ty>,
    method_type_scopes: BTreeSet<Site>,
    active_self: Option<Ty>,
    reactive_context: reactive::Context,
    reactive_reads: BTreeMap<Site, reactive::Reads>,
    active_reactive_reads: Option<reactive::Reads>,
    surface_aliases: BTreeMap<Site, Span>,
    derived_sites: BTreeSet<Site>,
    ambient: ambient::Ambient,
    active_generic_owner: Option<SymbolId>,
    declarations: BTreeMap<(Site, &'a str), SymbolId>,
    references: BTreeMap<Site, BTreeMap<&'a [String], Target>>,
    definitions: &'a [necrosis_resolve::Definition],
    locals: Vec<BTreeMap<String, Local>>,
    local_types: BTreeMap<Site, BTreeMap<String, Ty>>,
    unreachable_match_arms: BTreeSet<Site>,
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
            text_styles: BTreeMap::new(),
            element_styles: BTreeMap::new(),
            surface_parameters: BTreeMap::new(),
            mutable_globals: BTreeSet::new(),
            generic_names: BTreeMap::new(),
            copy_rules: BTreeMap::new(),
            enums: BTreeMap::new(),
            records: BTreeMap::new(),
            methods: BTreeMap::new(),
            grafts: BTreeMap::new(),
            graft_headers: BTreeMap::new(),
            graft_impls: BTreeMap::new(),
            bounds: BTreeMap::new(),
            associated_types: BTreeMap::new(),
            obligations: Vec::new(),
            projections: Vec::new(),
            method_calls: BTreeMap::new(),
            method_targets: BTreeMap::new(),
            method_probe: None,
            graft_calls: BTreeMap::new(),
            method_declarations: BTreeMap::new(),
            iterator_targets: BTreeMap::new(),
            expressions: BTreeMap::new(),
            impl_receivers: BTreeMap::new(),
            method_type_scopes: BTreeSet::new(),
            active_self: None,
            reactive_context: reactive::Context::Ordinary,
            reactive_reads: BTreeMap::new(),
            active_reactive_reads: None,
            surface_aliases: BTreeMap::new(),
            derived_sites: BTreeSet::new(),
            ambient: ambient::Ambient::default(),
            active_generic_owner: None,
            aliases: BTreeMap::new(),
            alias_schemes: BTreeMap::new(),
            active_aliases: BTreeSet::new(),
            declarations,
            references,
            definitions: &resolved.definitions,
            locals: Vec::new(),
            local_types: BTreeMap::new(),
            unreachable_match_arms: BTreeSet::new(),
            lesions: Vec::new(),
            deferred: Vec::new(),
        }
    }

    fn finish(mut self) -> Inferred {
        let native_witnesses = self.native_witnesses();
        self.deferred.sort_by_key(|span| site(*span));
        self.deferred.dedup();
        let mut copy_parameters = BTreeMap::<_, BTreeSet<_>>::new();
        for ((owner, name), bound) in self.bounds {
            if bound == bounds::Bound::Copy {
                copy_parameters.entry(owner).or_default().insert(name);
            }
        }
        Inferred {
            text_styles: self.text_styles,
            element_styles: self.element_styles,
            reactive_reads: self.reactive_reads,
            ambient_sources: self.ambient.reads,
            copy_rules: self.copy_rules,
            copy_parameters,
            method_targets: self.method_targets,
            graft_calls: self.graft_calls,
            native_witnesses,
            iterator_targets: self.iterator_targets,
            method_declarations: self
                .method_declarations
                .into_iter()
                .map(|(span, ty)| (span, self.solver.normalize(&ty)))
                .collect(),
            expressions: self
                .expressions
                .into_iter()
                .map(|(id, ty)| (id, self.solver.normalize(&ty)))
                .collect(),
            method_calls: self
                .method_calls
                .into_iter()
                .map(|(site, mut calls)| {
                    for call in &mut calls {
                        call.receiver = self.solver.normalize(&call.receiver);
                        call.result = self.solver.normalize(&call.result);
                    }
                    (site, calls)
                })
                .collect(),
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
            enum_payloads: self
                .enums
                .into_iter()
                .filter_map(|(id, variants)| {
                    Some((
                        id,
                        variants?
                            .into_iter()
                            .map(|variant| {
                                variant
                                    .payload
                                    .iter()
                                    .map(|ty| self.solver.normalize(ty))
                                    .collect()
                            })
                            .collect(),
                    ))
                })
                .collect(),
            generic_names: self.generic_names,
            unreachable_match_arms: self.unreachable_match_arms,
            lesions: self.lesions,
            deferred: self.deferred,
        }
    }

    fn defer<T>(&mut self, span: Span) -> Option<T> {
        self.record_opaque_read();
        self.deferred.push(span);
        None
    }

    fn target(&self, path: &[String], span: Span) -> Option<Target> {
        self.references.get(&site(span))?.get(path).copied()
    }

    fn declare(&mut self, item: &TomeItem, span: Span) {
        if let TomeItem::Token(token) = item {
            if let Some((id, ty)) = self
                .declaration(&format!("token.{}", token.path.join(".")), span)
                .zip(self.annotation(&token.ty, token.span))
            {
                self.globals.insert(id.0, ty);
            }
            return;
        }
        let (name, ty) = match item {
            TomeItem::Expose(inner) => {
                self.declare(&inner.node, span);
                return;
            }
            TomeItem::Rite(rite) | TomeItem::Culture(rite) | TomeItem::ExternC(rite) => {
                (&rite.name, self.signature(rite, span))
            }
            TomeItem::Surface(surface) => {
                self.declare_surface(surface, span);
                return;
            }
            TomeItem::Tissue(record) => {
                self.declare_fields(record, span);
                return;
            }
            TomeItem::Enum(decl) => {
                self.declare_enum(decl, span);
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
        let signature = self
            .declare_bounds(owner, &rite.generics, rite.span)
            .and_then(|()| self.rite_signature(rite));
        self.active_generic_owner = None;
        signature.map(|(params, ret)| Ty::Function(params, Box::new(ret)))
    }

    fn rite_signature(&mut self, rite: &RiteDecl) -> Option<(Vec<Ty>, Ty)> {
        self.parameter_signature(&rite.params, rite.ret.as_ref(), rite.span)
    }

    fn parameter_signature(
        &mut self,
        params: &[Param],
        ret: Option<&Type>,
        span: Span,
    ) -> Option<(Vec<Ty>, Ty)> {
        let params = params
            .iter()
            .map(|param| self.annotation(&param.ty, param.span))
            .collect::<Option<Vec<_>>>();
        let ret = match ret {
            Some(ret) => self.annotation(ret, span),
            None => Some(Ty::Void),
        };
        params.zip(ret)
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
            TomeItem::Rite(rite) | TomeItem::Culture(rite) => self.rite(rite, span),
            TomeItem::ExternC(rite) => {
                if let Some(Ty::Function(params, result)) = self.global(&rite.name, span) {
                    if rite.name == "main"
                        || !rite.generics.is_empty()
                        || params.iter().any(|ty| *ty != Ty::Int)
                        || !matches!(*result, Ty::Int | Ty::Void)
                    {
                        self.type_lesion(
                            "E214", span,
                            "C ABI requires a non-generic rite with int parameters and int or void return, named other than main".into(),
                            None,
                        );
                        return;
                    }
                }
                self.rite(rite, span);
            }
            TomeItem::Impl(block) => self.check_methods(block),
            TomeItem::Surface(surface) => self.check_surface(surface, span),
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
            TomeItem::Tissue(_)
            | TomeItem::Enum(_)
            | TomeItem::TypeAlias(_)
            | TomeItem::Graft(_)
            | TomeItem::GraftStmt(_)
            | TomeItem::DeriveCopy(_) => {}
            TomeItem::Token(decl) => self.check_design_token(decl, span),
        }
    }

    fn rite(&mut self, rite: &RiteDecl, span: Span) {
        let Some(Ty::Function(params, ret)) = self.global(&rite.name, span) else {
            self.deferred.push(span);
            return;
        };
        self.active_generic_owner = self.declaration(&rite.name, span);
        self.rite_body(rite, params, &ret);
        self.active_generic_owner = None;
    }

    fn rite_body(&mut self, rite: &RiteDecl, params: Vec<Ty>, ret: &Ty) {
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
            let fallthrough = self.block(body, Some(ret));
            if before.0 == self.deferred.len()
                && self.lesions[before.1..]
                    .iter()
                    .all(|lesion| lesion.severity != Severity::Error)
                && fallthrough != Some(Ty::Never)
            {
                self.check_pair(Some(ret), fallthrough.as_ref(), body.span, None);
            }
        }
        self.locals.pop();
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
            Stmt::Unpack(decl) => self.unpack(decl, ret),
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
        // The callback body runs on invocation, outside the render expression.
        let reads = self.active_reactive_reads.take();
        let tail = self.block(block, Some(&ret));
        self.active_reactive_reads = reads;
        self.locals.pop();
        let mut tail = tail?;
        // Event handlers may end with a pulse assignment without a semicolon.
        if self.reactive_context == reactive::Context::SurfaceEvent
            && block.tail.as_ref().is_some_and(|expr| {
                matches!(expr.node, Expr::Binary(necrosis_syntax::BinOp::Assign, ..))
            })
        {
            tail = Ty::Void;
        }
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

    fn unpack(&mut self, decl: &UnpackDecl, ret: Option<&Ty>) {
        let expected = decl
            .ty
            .as_ref()
            .and_then(|ty| self.annotation(ty, decl.span));
        let actual = self.expr(&decl.init, decl.span, ret);
        self.check_pair(expected.as_ref(), actual.as_ref(), decl.span, None);
        let mut seen = BTreeSet::new();
        for name in decl.pattern.bindings() {
            if !seen.insert(name) {
                let message = format!("duplicate pattern binding `{name}`");
                self.type_error(decl.span, message, None);
            }
        }
        self.unpack_parts(&decl.pattern, expected.or(actual).as_ref(), decl);
    }

    fn unpack_parts(&mut self, pattern: &Pattern, ty: Option<&Ty>, decl: &UnpackDecl) {
        match pattern {
            Pattern::Binding(name) => {
                self.bind(name, ty, decl.span, BindingMode::Monomorphic, decl.mutable);
            }
            Pattern::Tuple(items) => {
                let found = ty.map(|ty| self.solver.normalize(ty));
                let mismatch = match &found {
                    Some(Ty::Tuple(parts)) if parts.len() != items.len() => true,
                    Some(Ty::Void) if items.is_empty() => false,
                    Some(Ty::Tuple(_) | Ty::Var(_)) | None => false,
                    Some(_) => true,
                };
                if let Some(found) = found.filter(|_| mismatch) {
                    let message = format!("cannot unpack `{found}` into {} parts", items.len());
                    self.type_error(decl.span, message, None);
                    for name in pattern.bindings() {
                        self.bind(
                            name,
                            None,
                            decl.span,
                            BindingMode::Monomorphic,
                            decl.mutable,
                        );
                    }
                    return;
                }
                let members: Vec<_> = items.iter().map(|_| self.solver.fresh()).collect();
                let shape = Ty::tuple(members.clone());
                let matches = self.check_pair(ty, Some(&shape), decl.span, None);
                for (item, member) in items.iter().zip(&members) {
                    self.unpack_parts(item, matches.then_some(member), decl);
                }
            }
            // The parser accepts nothing else here but `_`.
            _ => {}
        }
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
                    .chain(
                        self.obligations
                            .iter()
                            .map(|obligation| obligation.ty.clone()),
                    )
                    .chain(
                        self.projections
                            .iter()
                            .map(|projection| projection.result.clone()),
                    )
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
            Type::Ref { mutable, inner } | Type::RegionRef { mutable, inner, .. } => {
                Some(Ty::Ref {
                    mutable: *mutable,
                    inner: Box::new(self.annotation(inner, span)?),
                })
            }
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
            Type::Tuple(items) => Some(Ty::tuple(
                items
                    .iter()
                    .map(|ty| self.annotation(ty, span))
                    .collect::<Option<Vec<_>>>()?,
            )),
            Type::Unit => Some(Ty::Void),
        }
    }

    fn named_type(&mut self, path: &[String], args: &[Type], span: Span) -> Option<Ty> {
        if let ([parameter, member], Some(Target::Symbol(id))) = (path, self.target(path, span)) {
            if self.definitions[id.0].kind.is_none() {
                return self.project_parameter(id, parameter, member, args, span);
            }
        }
        if let Some(Target::Symbol(id)) = self.target(path, span) {
            let definition = &self.definitions[id.0];
            if let Some(associated) = self
                .associated_types
                .get(&(site(definition.span), definition.name.clone()))
            {
                return if args.is_empty() {
                    Some(associated.clone())
                } else {
                    self.defer(span)
                };
            }
        }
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
            Some(Target::Symbol(id))
                if self.definitions[id.0].kind.is_none()
                    && self
                        .method_type_scopes
                        .contains(&site(self.definitions[id.0].span)) =>
            {
                if args.is_empty() {
                    Some(Ty::Parameter {
                        owner: id,
                        name: self.definitions[id.0].name.clone(),
                    })
                } else {
                    self.defer(span)
                }
            }
            Some(Target::Builtin("Self")) if args.is_empty() => {
                self.active_self.clone().or_else(|| self.defer(span))
            }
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
            Some(Target::Builtin("Map")) if args.len() == 2 => Some(Ty::Map(
                Box::new(self.annotation(&args[0], span)?),
                Box::new(self.annotation(&args[1], span)?),
            )),
            Some(Target::Builtin("Set")) if args.len() == 1 => {
                Some(Ty::Set(Box::new(self.annotation(&args[0], span)?)))
            }
            Some(Target::Builtin("Queue")) if args.len() == 1 => {
                Some(Ty::Queue(Box::new(self.annotation(&args[0], span)?)))
            }
            Some(Target::Builtin(name)) if args.is_empty() => {
                primitive(name).or_else(|| self.defer(span))
            }
            Some(Target::Symbol(id)) if self.aliases.contains_key(&id.0) => {
                self.expand_alias(id, args, span)
            }
            Some(Target::Symbol(id))
                if self.records.contains_key(&id.0) || self.enums.contains_key(&id.0) =>
            {
                self.nominal_type(id, args, span)
            }
            _ => self.defer(span),
        }
    }

    fn expr(&mut self, expr: &Expr, span: Span, ret: Option<&Ty>) -> Option<Ty> {
        let ty = self.expr_inner(expr, span, ret)?;
        self.record_pulse_place(expr, &ty, span);
        self.expressions.insert(expression_id(expr), ty.clone());
        Some(ty)
    }

    fn expr_inner(&mut self, expr: &Expr, span: Span, ret: Option<&Ty>) -> Option<Ty> {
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
            Expr::Tuple(items) => Some(Ty::tuple(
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
            Expr::Method(receiver, name, args) => {
                if !self.derived_effect("call a method with unverified effects", span, None) {
                    return None;
                }
                self.record_opaque_read();
                self.method_call(expr, receiver, name, args, span, ret)
            }
            Expr::Unary(op, value) => self.unary(*op, value, span, ret),
            Expr::Binary(op, left, right) => self.binary(*op, left, right, span, ret),
            Expr::Range(start, end, _) => self.range(start, end, span, ret),
            Expr::Index(base, index) => self.index(base, index, span, ret),
            Expr::Struct(name, fields) => self.construct_record(name, fields, span, ret),
            Expr::Field(base, name) => {
                if let Some(path) = expr.design_token_name() {
                    self.design_token_type(&path, span)
                } else {
                    self.field(base, name, span, ret)
                }
            }
            Expr::Block(block) => self.block(block, ret),
            Expr::If(node) => self.if_value(node, span, ret, true),
            Expr::Closure(params, body) => self.ordinary_closure(params, body),
            Expr::Match(node) => self.match_value(node, span, ret, true),
            Expr::Try(value) => self.propagate(value, span, ret),
            Expr::Return(value) => {
                let actual = self.expr(value, span, ret);
                if actual != Some(Ty::Never) {
                    self.check_pair(ret, actual.as_ref(), span, None);
                }
                Some(Ty::Never)
            }
            _ => self.defer(span),
        }
    }

    fn value(&mut self, path: &[String], span: Span) -> Option<(Ty, Option<Span>)> {
        if let [name] = path {
            if let Some(local) = self.locals.iter().rev().find_map(|frame| frame.get(name)) {
                let ty = self.solver.instantiate(local.scheme.as_ref()?);
                let (mutable, origin) = (local.mutable, local.span);
                if !self.reactive_read(&ty, mutable, span, origin) {
                    return None;
                }
                self.record_derived_read(origin);
                return Some((ty, Some(origin)));
            }
        }
        match self.target(path, span) {
            Some(Target::Symbol(id)) => {
                let Some(ty) = self.globals.get(&id.0).cloned() else {
                    return self.defer(span);
                };
                let ty = if let Some(names) = self.generic_names.get(&id.0) {
                    let replacements: BTreeMap<_, _> = names
                        .iter()
                        .map(|name| (name.as_str(), self.solver.fresh()))
                        .collect();
                    let obligations = replacements
                        .iter()
                        .filter_map(|(name, ty)| {
                            self.bound(id, name).map(|bound| bounds::Obligation {
                                ty: ty.clone(),
                                bound: bound.specialize(id, &replacements),
                                span,
                            })
                        })
                        .collect::<Vec<_>>();
                    self.obligations.extend(obligations);
                    let specialized = specialize(&ty, id, &replacements);
                    self.instantiate_projections(&specialized, span)
                } else {
                    ty
                };
                let origin = self.definitions[id.0].span;
                self.reactive_read(&ty, self.mutable_globals.contains(&id.0), span, origin)
                    .then_some((ty, Some(origin)))
            }
            Some(Target::Variant { tissue, ordinal }) => self
                .enum_variant(tissue, ordinal, span)
                .map(|(ty, origin)| (ty, Some(origin))),
            Some(Target::Builtin(name)) => self.builtin_value(name, span).map(|ty| (ty, None)),
            _ => self.defer(span),
        }
    }

    fn builtin_value(&mut self, name: &str, span: Span) -> Option<Ty> {
        let function = |params, output| Ty::Function(params, Box::new(output));
        let result = |value| Ty::Result(Box::new(value), Box::new(Ty::Str));
        Some(match name {
            "Some" | "None" | "Ok" | "Err" => self.variant_value(name),
            "panic" => function(vec![Ty::Str], Ty::Never),
            "format" => {
                self.type_error(
                    span,
                    "format must be called directly with a literal template".into(),
                    None,
                );
                return None;
            }
            "assert_eq" => {
                let operand = self.solver.fresh();
                self.obligations.push(bounds::Obligation {
                    ty: operand.clone(),
                    bound: bounds::Bound::Eq,
                    span,
                });
                function(vec![operand.clone(), operand], Ty::Void)
            }
            "println" | "eprintln" | "print" => {
                // Display bounds are checked once graft constraints are available.
                function(vec![self.solver.fresh()], Ty::Void)
            }
            "display" => function(vec![self.solver.fresh()], Ty::Str),
            "read_line" | "read_all" => function(Vec::new(), result(Ty::Str)),
            "read_to_string" => function(vec![Ty::Str], result(Ty::Str)),
            "args" => function(Vec::new(), Ty::Vec(Box::new(Ty::Str))),
            "write" => function(vec![Ty::Str, Ty::Str], result(Ty::Void)),
            "from_bytes" => {
                let bytes = Ty::Ref {
                    mutable: false,
                    inner: Box::new(Ty::Vec(Box::new(Ty::Int))),
                };
                function(vec![bytes], result(Ty::Str))
            }
            "write_bytes" => {
                let bytes = Ty::Ref {
                    mutable: false,
                    inner: Box::new(Ty::Vec(Box::new(Ty::Int))),
                };
                function(vec![Ty::Str, bytes], result(Ty::Void))
            }
            "read_bytes" => {
                let bytes = Ty::Ref {
                    mutable: true,
                    inner: Box::new(Ty::Vec(Box::new(Ty::Int))),
                };
                function(vec![Ty::Str, bytes], result(Ty::Void))
            }
            "Vec::new" => function(Vec::new(), Ty::Vec(Box::new(self.solver.fresh()))),
            "Map::new" => {
                let key = self.solver.fresh();
                let value = self.solver.fresh();
                function(Vec::new(), Ty::Map(Box::new(key), Box::new(value)))
            }
            "Set::new" => function(Vec::new(), Ty::Set(Box::new(self.solver.fresh()))),
            "Queue::new" => function(Vec::new(), Ty::Queue(Box::new(self.solver.fresh()))),
            "pulse" => {
                let item = self.solver.fresh();
                function(vec![item.clone()], Ty::Pulse(Box::new(item)))
            }
            "ui::spawn" => function(vec![function(Vec::new(), Ty::Void)], Ty::Void),
            "ui::show" => function(vec![Ty::Surface], Ty::Void),
            "width" | "height" => Ty::Length,
            _ => return self.defer(span),
        })
    }

    fn call(&mut self, callee: &Expr, args: &[Expr], span: Span, ret: Option<&Ty>) -> Option<Ty> {
        if matches!(callee, Expr::Ident(name) if name == "ambient") {
            return self.read_ambient(args, span);
        }
        if !self.derived_call_allowed(callee, span) {
            return None;
        }
        let target = match callee {
            Expr::Ident(name) => self.target(std::slice::from_ref(name), span),
            Expr::Path(path) => self.target(path, span),
            _ => None,
        };
        match target {
            Some(Target::Builtin("ui::show")) => return self.show_surface(args, span, ret),
            Some(Target::Symbol(id)) if self.surface_parameters.contains_key(&id.0) => {
                return self.construct_surface(id, args, span, ret);
            }
            Some(Target::Builtin("format")) => return self.check_format(args, Ty::Str, span, ret),
            Some(Target::Builtin("panic")) if args.len() > 1 => {
                return self.check_format(args, Ty::Never, span, ret);
            }
            _ => {}
        }
        if !matches!(
            target,
            Some(
                Target::Builtin("Some" | "None" | "Ok" | "Err" | "pulse") | Target::Variant { .. }
            )
        ) {
            self.record_opaque_read();
        }
        let callable = match callee {
            Expr::Ident(name) => self.value(std::slice::from_ref(name), span),
            Expr::Path(path) => self.value(path, span),
            _ => self.expr(callee, span, ret).map(|ty| (ty, None)),
        };
        let ui_spawn = self.is_ui_spawn(callee, span);
        let params = args
            .iter()
            .map(|arg| match arg {
                Expr::Closure(params, block) if ui_spawn => {
                    self.surface_event_closure(params, block)
                }
                _ => self.expr(arg, span, ret),
            })
            .collect::<Option<Vec<_>>>();
        let ((callable, origin), params) = callable.zip(params)?;
        self.check_call(&callable, params, span, origin)
    }

    fn check_call(
        &mut self,
        callable: &Ty,
        params: Vec<Ty>,
        span: Span,
        origin: Option<Span>,
    ) -> Option<Ty> {
        let result = self.solver.fresh();
        let success = if let Ty::Function(expected, _) = self.solver.normalize(callable) {
            let mut actual = params;
            for (expected, actual) in expected.iter().zip(&mut actual) {
                if let Some(payload) = self.pulse_read_for(expected, actual) {
                    *actual = payload;
                }
                if let Some(coerced) = self.coerce_borrow(expected, actual) {
                    *actual = coerced;
                }
            }
            let call = Ty::Function(actual, Box::new(result.clone()));
            self.check_pair(Some(callable), Some(&call), span, origin)
        } else {
            let call = Ty::Function(params, Box::new(result.clone()));
            self.check_pair(Some(&call), Some(callable), span, origin)
        };
        if success {
            self.resolve_projections(false);
            // Block reachability checks must see a diverging call immediately.
            if self.solver.normalize(&result) == Ty::Never {
                Some(Ty::Never)
            } else {
                Some(result)
            }
        } else {
            None
        }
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
        let payload = self.pulse_read_for(expected, found);
        let found = payload.as_ref().unwrap_or(found);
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
        self.type_lesion("E201", span, message, origin);
    }

    fn type_lesion(&mut self, code: &str, span: Span, message: String, origin: Option<Span>) {
        self.lesions.push(Lesion {
            severity: Severity::Error,
            code: code.into(),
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
