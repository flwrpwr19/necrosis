//! Type checks shared by child elements and surface constructor expressions.

use std::collections::BTreeMap;

use necrosis_diags::{nearby_name, Span};
use necrosis_resolve::SymbolId;
use necrosis_syntax::{Expr, SurfaceDecl};

use super::Checker;
use crate::Ty;

#[derive(Clone)]
pub(super) struct Parameter {
    name: String,
    ty: Option<Ty>,
    pub(super) span: Span,
}

impl Checker<'_> {
    pub(super) fn declare_surface(&mut self, surface: &SurfaceDecl, span: Span) {
        let Some(id) = self.declaration(&surface.name, span) else {
            return;
        };
        let mut names = BTreeMap::new();
        for param in &surface.params {
            if let Some(first) = names.insert(param.name.as_str(), param.span) {
                self.type_lesion(
                    "E405",
                    param.span,
                    format!("duplicate surface parameter `{}`", param.name),
                    Some(first),
                );
            }
        }
        let params: Vec<_> = surface
            .params
            .iter()
            .map(|param| Parameter {
                name: param.name.clone(),
                ty: self.annotation(&param.ty, param.span),
                span: param.span,
            })
            .collect();
        if let Some(types) = params
            .iter()
            .map(|param| param.ty.clone())
            .collect::<Option<Vec<_>>>()
        {
            self.globals
                .insert(id.0, Ty::Function(types, Box::new(Ty::Surface)));
        }
        self.surface_parameters.insert(id.0, params);
    }

    pub(super) fn construct_surface(
        &mut self,
        id: SymbolId,
        args: &[Expr],
        span: Span,
        ret: Option<&Ty>,
    ) -> Option<Ty> {
        let params = self.surface_parameters.get(&id.0)?.clone();
        let origin = self.definitions[id.0].span;
        let mut supplied = vec![false; params.len()];
        let mut valid = true;
        for arg in args {
            let (index, value) = if let Expr::NamedArgument(name, value) = arg {
                let index = params.iter().position(|param| param.name == *name);
                if index.is_none() {
                    self.type_lesion(
                        "E405",
                        span,
                        format!("unknown surface argument `{name}`"),
                        Some(origin),
                    );
                    if let Some(suggestion) =
                        nearby_name(name, params.iter().map(|param| param.name.as_str()))
                    {
                        self.lesions.last_mut().expect("argument lesion").prognosis =
                            Some(format!("did you mean `{suggestion}`?"));
                    }
                }
                (index, value.as_ref())
            } else {
                let index = supplied.iter().position(|provided| !provided);
                if index.is_none() {
                    self.type_lesion(
                        "E405",
                        span,
                        "unexpected positional surface argument".into(),
                        Some(origin),
                    );
                }
                (index, arg)
            };
            let actual = match (value, index.and_then(|index| params[index].ty.as_ref())) {
                (Expr::Closure(params, body), Some(Ty::Function(_, output)))
                    if **output == Ty::Void =>
                {
                    self.surface_event_closure(params, body)
                }
                _ => self.expr(value, span, ret),
            };
            if let Some(index) = index {
                let param = &params[index];
                if std::mem::replace(&mut supplied[index], true) {
                    self.type_lesion(
                        "E405",
                        span,
                        format!("duplicate argument `{}`", param.name),
                        Some(param.span),
                    );
                    valid = false;
                } else {
                    valid &=
                        self.check_pair(param.ty.as_ref(), actual.as_ref(), span, Some(param.span));
                }
            } else {
                valid = false;
            }
        }
        let missing: Vec<_> = params
            .iter()
            .zip(supplied)
            .filter(|(_, supplied)| !supplied)
            .map(|(param, _)| format!("`{}`", param.name))
            .collect();
        if !missing.is_empty() {
            self.type_lesion(
                "E405",
                span,
                format!("missing surface arguments {}", missing.join(", ")),
                Some(origin),
            );
            valid = false;
        }
        valid.then_some(Ty::Surface)
    }

    pub(super) fn show_surface(
        &mut self,
        args: &[Expr],
        span: Span,
        ret: Option<&Ty>,
    ) -> Option<Ty> {
        let mut actual: Vec<_> = args
            .iter()
            .map(|arg| self.expr(arg, span, ret))
            .collect::<Option<_>>()?;
        if let [value] = actual.as_mut_slice() {
            if matches!(self.solver.normalize(value), Ty::Function(params, output)
                if params.is_empty() && *output == Ty::Surface)
            {
                *value = Ty::Surface;
            }
        }
        let signature = Ty::Function(vec![Ty::Surface], Box::new(Ty::Void));
        self.check_call(&signature, actual, span, None)
    }
}
