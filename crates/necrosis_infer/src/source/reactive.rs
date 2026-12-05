//! Type and effect checks for reactive expressions in surfaces.

use std::collections::BTreeMap;

use necrosis_diags::Span;
use necrosis_resolve::Target;
use necrosis_syntax::{Block, Expr, Param, SurfaceBody, SurfaceDecl, SurfaceItem};

use super::Checker;
use crate::{BindingMode, Ty};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Context {
    Ordinary,
    Derived,
    SurfaceEvent,
}

impl Checker<'_> {
    pub(super) fn check_surface(&mut self, surface: &SurfaceDecl) {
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
        self.surface_body(&surface.body);
        self.locals.pop();
        // The remaining surface rules belong to the surface semantics pass.
        self.deferred.push(surface.span);
    }

    fn surface_body(&mut self, body: &SurfaceBody) {
        self.locals.push(BTreeMap::new());
        for item in &body.items {
            match &item.node {
                SurfaceItem::Derived(decl) => {
                    let expected = self.annotation(&decl.ty, item.span);
                    self.reactive_context = Context::Derived;
                    let actual = self.expr(&decl.value, item.span, None);
                    self.reactive_context = Context::Ordinary;
                    self.check_pair(expected.as_ref(), actual.as_ref(), item.span, None);
                    self.bind(
                        &decl.name,
                        expected.as_ref(),
                        item.span,
                        BindingMode::Monomorphic,
                        false,
                    );
                }
                SurfaceItem::Vessel(decl) => self.vessel(decl, None),
                SurfaceItem::Element(element) => {
                    for argument in &element.args {
                        let Expr::NamedArgument(name, value) = argument else {
                            self.expr(argument, item.span, None);
                            continue;
                        };
                        if let Expr::Closure(params, block) = value.as_ref() {
                            if name.starts_with("on_") {
                                self.surface_event_closure(params, block);
                                continue;
                            }
                        }
                        self.expr(value, item.span, None);
                    }
                    if let Some(child) = &element.body {
                        self.surface_body(child);
                    }
                }
                SurfaceItem::When(node) => {
                    let condition = self.expr(&node.condition, item.span, None);
                    self.check_pair(Some(&Ty::Bool), condition.as_ref(), item.span, None);
                    self.surface_body(&node.body);
                }
                SurfaceItem::Ambient(node) => {
                    let ty = self.annotation(&node.ty, item.span);
                    let actual = self.expr(&node.value, item.span, None);
                    self.check_pair(ty.as_ref(), actual.as_ref(), item.span, None);
                    self.locals.push(BTreeMap::new());
                    self.bind(
                        &node.name,
                        ty.as_ref(),
                        item.span,
                        BindingMode::Monomorphic,
                        false,
                    );
                    self.surface_body(&node.body);
                    self.locals.pop();
                }
                SurfaceItem::Property(property) => {
                    self.expr(&property.value, item.span, None);
                }
            }
        }
        self.locals.pop();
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
