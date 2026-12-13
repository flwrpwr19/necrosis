//! Type and effect checks for reactive expressions in surfaces.

use std::collections::BTreeMap;

use necrosis_diags::Span;
use necrosis_resolve::Target;
use necrosis_syntax::{
    interpolation_paths, Block, Expr, Param, SurfaceBody, SurfaceDecl, SurfaceItem, VesselDecl,
};

use super::{expression_id, site, widgets::Widget, Checker};
use crate::{BindingMode, Ty};

/// A pulse reached through a binding or ambient provider.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PulseDependency {
    /// Declaration of the root binding or provider.
    pub declaration: Span,
    /// Steps traversed from the root to the pulse, in source order.
    pub projections: Vec<PulseProjection>,
}

/// One step in a pulse access path.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum PulseProjection {
    /// A named or positional field.
    Field(String),
    /// An integer literal index.
    Index(i64),
    /// A runtime index that can select any element of the collection.
    AnyIndex,
    /// A slice selected by a range expression.
    Slice,
}

#[derive(Debug, Default)]
pub(super) struct Reads {
    pub(super) pulses: Vec<PulseDependency>,
    pub(super) derived: Vec<Span>,
    pub(super) ambient: Vec<Span>,
    pub(super) opaque: bool,
}

fn push_once<T: PartialEq>(reads: &mut Vec<T>, read: T) {
    if !reads.contains(&read) {
        reads.push(read);
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Context {
    Ordinary,
    Derived,
    SurfaceEvent,
}

impl Checker<'_> {
    pub(super) fn check_surface(&mut self, surface: &SurfaceDecl, span: Span) {
        self.ambient.surface = self.declaration(&surface.name, span);
        self.locals.push(BTreeMap::new());
        for param in &surface.params {
            let ty = self.annotation(&param.ty, param.span);
            self.bind(
                &param.name,
                ty.as_ref(),
                param.span,
                BindingMode::Monomorphic,
                false,
            );
        }
        self.surface_body(&surface.body, None);
        self.surface_aliases.clear();
        self.ambient.surface = None;
        self.locals.pop();
        // The remaining surface rules belong to the surface semantics pass.
        self.deferred.push(surface.span);
    }

    fn surface_body(&mut self, body: &SurfaceBody, parent: Option<Widget<'_>>) {
        self.locals.push(BTreeMap::new());
        for item in &body.items {
            match &item.node {
                SurfaceItem::Derived(decl) => {
                    let expected = self.annotation(&decl.ty, item.span);
                    self.reactive_context = Context::Derived;
                    let actual = self.capture_reactive_reads(item.span, |checker| {
                        checker.expr(&decl.value, item.span, None)
                    });
                    self.reactive_context = Context::Ordinary;
                    self.check_pair(expected.as_ref(), actual.as_ref(), item.span, None);
                    self.derived_sites.insert(site(item.span));
                    self.bind(
                        &decl.name,
                        expected.as_ref(),
                        item.span,
                        BindingMode::Monomorphic,
                        false,
                    );
                }
                SurfaceItem::Vessel(decl) => self.surface_vessel(decl),
                SurfaceItem::Element(element) => {
                    if let Some(style) = &element.style {
                        self.check_element_style(&style.join("."), element.span);
                    }
                    if let Some(parent) = parent.filter(|widget| !widget.accepts_children()) {
                        self.type_lesion(
                            "E405",
                            item.span,
                            format!("`{}` does not accept child elements", parent.name),
                            None,
                        );
                    }
                    let widget = self.capture_reactive_reads(item.span, |checker| {
                        checker.widget(element, item.span)
                    });
                    if let Some(child) = &element.body {
                        self.surface_body(child, widget);
                    }
                }
                SurfaceItem::When(node) => {
                    let condition = self.capture_reactive_reads(item.span, |checker| {
                        checker.expr(&node.condition, item.span, None)
                    });
                    self.check_pair(Some(&Ty::Bool), condition.as_ref(), item.span, None);
                    self.surface_body(&node.body, parent);
                }
                SurfaceItem::Ambient(node) => {
                    let ty = self.ambient.types.get(&site(item.span)).cloned().flatten();
                    let actual = self.capture_reactive_reads(item.span, |checker| {
                        checker.expr(&node.value, item.span, None)
                    });
                    self.check_pair(ty.as_ref(), actual.as_ref(), item.span, None);
                    self.ambient.local.push((node.name.clone(), item.span));
                    self.surface_body(&node.body, parent);
                    self.ambient.local.pop();
                }
                SurfaceItem::Property(property) => {
                    self.capture_reactive_reads(item.span, |checker| {
                        checker.widget_property(
                            parent,
                            &property.path.join("."),
                            &property.value,
                            item.span,
                        );
                    });
                }
            }
        }
        self.locals.pop();
    }

    fn capture_reactive_reads<T>(&mut self, span: Span, check: impl FnOnce(&mut Self) -> T) -> T {
        let previous = self.active_reactive_reads.replace(Reads::default());
        let result = check(self);
        if let Some(reads) = std::mem::replace(&mut self.active_reactive_reads, previous) {
            if reads.opaque
                || !reads.pulses.is_empty()
                || !reads.derived.is_empty()
                || !reads.ambient.is_empty()
            {
                self.reactive_reads.insert(site(span), reads);
            }
        }
        result
    }

    fn surface_vessel(&mut self, decl: &VesselDecl) {
        if let (false, Some(Expr::Ident(name))) = (decl.mutable, &decl.init) {
            if let Some(binding) = self.locals.iter().rev().find_map(|frame| frame.get(name)) {
                let origin = self
                    .surface_aliases
                    .get(&site(binding.span))
                    .copied()
                    .unwrap_or(binding.span);
                if !binding.mutable && self.is_surface_parameter(origin) {
                    self.surface_aliases.insert(site(decl.span), origin);
                }
            }
        }
        self.vessel(decl, None);
    }

    fn is_surface_parameter(&self, declaration: Span) -> bool {
        self.ambient
            .surface
            .and_then(|id| self.surface_parameters.get(&id.0))
            .is_some_and(|params| params.iter().any(|param| param.span == declaration))
    }

    fn record_pulse(&mut self, declaration: Span, projections: Vec<PulseProjection>) {
        let declaration = self
            .surface_aliases
            .get(&site(declaration))
            .copied()
            .unwrap_or(declaration);
        let is_parameter = self.is_surface_parameter(declaration);
        if let Some(reads) = &mut self.active_reactive_reads {
            // A local, global, or provider can hold a pulse from another
            // binding. Until its identity is known, keep the written path
            // for inspection and invalidate conservatively.
            reads.opaque |= !is_parameter;
            push_once(
                &mut reads.pulses,
                PulseDependency {
                    declaration,
                    projections,
                },
            );
        }
    }

    pub(super) fn record_derived_read(&mut self, declaration: Span) {
        if let Some(reads) = &mut self.active_reactive_reads {
            if self.derived_sites.contains(&site(declaration)) {
                push_once(&mut reads.derived, declaration);
            }
        }
    }

    pub(super) fn record_ambient_reads(&mut self, sources: &[Span]) {
        if let Some(reads) = &mut self.active_reactive_reads {
            for &source in sources {
                push_once(&mut reads.ambient, source);
            }
        }
    }

    pub(super) fn record_opaque_read(&mut self) {
        if let Some(reads) = &mut self.active_reactive_reads {
            reads.opaque = true;
        }
    }

    pub(super) fn record_pulse_place(&mut self, expr: &Expr, ty: &Ty, span: Span) {
        if self.active_reactive_reads.is_none()
            || !matches!(self.solver.normalize(ty), Ty::Pulse(_))
        {
            return;
        }
        let mut base = expr;
        let mut projections = Vec::new();
        loop {
            let (parent, projection) = match base {
                Expr::Field(parent, name) => (parent, PulseProjection::Field(name.clone())),
                Expr::Index(parent, index) => {
                    let projection =
                        match index.as_ref() {
                            Expr::Int(index) => PulseProjection::Index(*index),
                            _ if self.expressions.get(&expression_id(index)).is_some_and(
                                |ty| matches!(self.solver.normalize(ty), Ty::Range(_)),
                            ) =>
                            {
                                PulseProjection::Slice
                            }
                            _ => PulseProjection::AnyIndex,
                        };
                    (parent, projection)
                }
                _ => break,
            };
            projections.push(projection);
            base = parent;
        }
        projections.reverse();
        let path = match base {
            Expr::Ident(name) => std::slice::from_ref(name),
            Expr::Path(path) => path,
            Expr::Call(callee, args) if matches!(callee.as_ref(), Expr::Ident(name) if name == "ambient") =>
            {
                if let [Expr::Ident(name)] = args.as_slice() {
                    if let Some(sources) = self
                        .ambient
                        .reads
                        .get(&site(span))
                        .and_then(|reads| reads.get(name))
                        .cloned()
                    {
                        for source in sources {
                            self.record_pulse(source, projections.clone());
                        }
                    }
                }
                return;
            }
            _ => {
                self.record_opaque_read();
                return;
            }
        };
        let local = if let [name] = path {
            self.locals
                .iter()
                .rev()
                .find_map(|frame| frame.get(name).map(|binding| binding.span))
        } else {
            None
        };
        let origin = local.or_else(|| match self.target(path, span) {
            Some(Target::Symbol(id)) => Some(self.definitions[id.0].span),
            _ => None,
        });
        if let Some(origin) = origin {
            self.record_pulse(origin, projections);
        }
    }

    pub(super) fn text_argument(&mut self, expr: &Expr, span: Span) -> Option<Ty> {
        if let Expr::Str(template) = expr {
            let paths = match interpolation_paths(template) {
                Ok(paths) => paths,
                Err(message) => {
                    self.type_error(span, message.into(), None);
                    return None;
                }
            };
            for path in paths {
                let (mut ty, origin) = self.value(&[path[0].into()], span)?;
                let fields = &path[1..];
                for field in fields {
                    ty = self.field_on_type(&ty, field, span)?;
                }
                if let Some(origin) =
                    origin.filter(|_| matches!(self.solver.normalize(&ty), Ty::Pulse(_)))
                {
                    self.record_pulse(
                        origin,
                        fields
                            .iter()
                            .map(|field| PulseProjection::Field((*field).into()))
                            .collect(),
                    );
                }
            }
        }
        self.expr(expr, span, None)
    }

    pub(super) fn ordinary_closure(&mut self, params: &[Param], block: &Block) -> Option<Ty> {
        let previous = self.reactive_context;
        if previous == Context::SurfaceEvent {
            self.reactive_context = Context::Ordinary;
        }
        let ty = self.closure(params, block);
        self.reactive_context = previous;
        ty
    }

    pub(super) fn surface_event_closure(&mut self, params: &[Param], block: &Block) -> Option<Ty> {
        let previous = std::mem::replace(&mut self.reactive_context, Context::SurfaceEvent);
        let ty = self.closure(params, block);
        self.reactive_context = previous;
        ty
    }

    pub(super) fn is_ui_spawn(&self, callee: &Expr, span: Span) -> bool {
        let path = match callee {
            Expr::Ident(name) => std::slice::from_ref(name),
            Expr::Path(path) => path,
            _ => return false,
        };
        self.target(path, span) == Some(Target::Builtin("ui::spawn"))
    }

    pub(super) fn derived_effect(
        &mut self,
        action: &str,
        span: Span,
        origin: Option<Span>,
    ) -> bool {
        if self.reactive_context != Context::Derived {
            return true;
        }
        self.type_lesion(
            "E403",
            span,
            format!("derived expression cannot {action}"),
            origin,
        );
        false
    }

    pub(super) fn derived_call_allowed(&mut self, callee: &Expr, span: Span) -> bool {
        if self.reactive_context != Context::Derived {
            return true;
        }
        let path = match callee {
            Expr::Ident(name) if !self.locals.iter().any(|frame| frame.contains_key(name)) => {
                std::slice::from_ref(name)
            }
            Expr::Path(path) => path,
            _ => return self.derived_effect("call a rite with unverified effects", span, None),
        };
        match self.target(path, span) {
            Some(
                Target::Variant { .. } | Target::Builtin("Some" | "None" | "Ok" | "Err" | "format"),
            ) => true,
            Some(Target::Symbol(id)) => self.derived_effect(
                "call a rite with unverified effects",
                span,
                Some(self.definitions[id.0].span),
            ),
            _ => self.derived_effect("call a rite with unverified effects", span, None),
        }
    }

    pub(super) fn reactive_read(
        &mut self,
        ty: &Ty,
        mutable: bool,
        span: Span,
        origin: Span,
    ) -> bool {
        if self.reactive_context != Context::Derived {
            return true;
        }
        match self.solver.normalize(ty) {
            Ty::Pulse(_) => true,
            Ty::Ref { mutable: true, .. } => {
                self.derived_effect("read an exclusive reference", span, Some(origin))
            }
            _ if mutable => {
                self.derived_effect("read a non-reactive mutable vessel", span, Some(origin))
            }
            _ => true,
        }
    }

    pub(super) fn pulse_value(&self, ty: Ty) -> Ty {
        match self.solver.normalize(&ty) {
            Ty::Pulse(payload) => *payload,
            _ => ty,
        }
    }

    pub(super) fn pulse_read_for(&self, expected: &Ty, actual: &Ty) -> Option<Ty> {
        match (
            self.solver.normalize(expected),
            self.solver.normalize(actual),
        ) {
            (Ty::Pulse(_) | Ty::Var(_) | Ty::Parameter { .. }, _) => None,
            (_, Ty::Pulse(payload)) => Some(*payload),
            _ => None,
        }
    }
}
