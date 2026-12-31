//! Declaration and lookup of instance methods.

use std::collections::BTreeMap;

use necrosis_diags::{FileId, Severity, Span};
use necrosis_resolve::{Resolved, SymbolId};
use necrosis_syntax::{Expr, ImplBlock, RiteDecl, TomeItem};

use super::{places::Place, site, Checker, Inferred};
use crate::{BindingMode, Solver, Ty};

#[derive(Clone)]
pub(super) struct Method {
    pub(super) params: Vec<Ty>,
    pub(super) ret: Ty,
    pub(super) span: Span,
    pub(super) impl_span: Span,
}

/// How a resolved method receives its `self` argument.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MethodReceiver {
    Value,
    Shared,
    Mutable,
}

#[derive(Debug)]
pub(super) struct CallSite {
    name: String,
    pub(super) receiver: Ty,
    mode: MethodReceiver,
    pub(super) result: Ty,
}

pub(super) struct Probe<'a> {
    file: FileId,
    marker: &'a str,
    matches: Option<Vec<(String, Ty)>>,
}

impl Probe<'_> {
    pub(super) fn found(&self) -> bool {
        self.matches.is_some()
    }
}

/// Look up graft methods at a temporary method call in an editor snapshot.
#[must_use]
pub fn complete(resolved: &Resolved, file: FileId, marker: &str) -> Vec<(String, Ty)> {
    if resolved
        .lesions
        .iter()
        .any(|lesion| lesion.severity == Severity::Error)
    {
        return Vec::new();
    }
    let mut checker = Checker::new(resolved);
    checker.method_probe = Some(Probe {
        file,
        marker,
        matches: None,
    });
    super::check_tomes(checker, resolved)
        .method_probe
        .and_then(|probe| probe.matches)
        .unwrap_or_default()
}

impl Inferred {
    /// The declaration selected by a statically resolved method expression.
    #[must_use]
    pub fn method_target(&self, expression: &Expr) -> Option<Span> {
        self.method_targets
            .get(&super::expression_id(expression))
            .copied()
    }

    /// Graft identity and arguments for a method selected through a bound.
    #[must_use]
    pub fn graft_call(&self, expression: &Expr) -> Option<(SymbolId, &[Ty])> {
        let (graft, arguments) = self.graft_calls.get(&super::expression_id(expression))?;
        Some((*graft, arguments))
    }

    /// Checked function tissue of a method implementation.
    #[must_use]
    pub fn method_declaration(&self, span: Span) -> Option<&Ty> {
        self.method_declarations.get(&site(span))
    }

    /// Receiver access and result type used by ownership lowering.
    #[must_use]
    pub fn method_signature(
        &self,
        span: Span,
        name: &str,
        receiver: Option<&Ty>,
    ) -> Option<(MethodReceiver, &Ty)> {
        let receiver = receiver.map(|mut ty| {
            while let Ty::Ref { inner, .. } | Ty::Owned(inner) = ty {
                ty = inner;
            }
            ty
        });
        let mut signatures = self
            .method_calls
            .get(&site(span))?
            .iter()
            .filter_map(|call| {
                (call.name == name && receiver.unwrap_or(&call.receiver) == &call.receiver)
                    .then_some((call.mode, &call.result))
            });
        let first = signatures.next()?;
        signatures
            .all(|signature| signature == first)
            .then_some(first)
    }
}

impl Checker<'_> {
    pub(super) fn record_method_call(
        &mut self,
        span: Span,
        name: &str,
        receiver: &Ty,
        mode: MethodReceiver,
        result: &Ty,
    ) {
        self.method_calls
            .entry(site(span))
            .or_default()
            .push(CallSite {
                name: name.into(),
                receiver: receiver.clone(),
                mode,
                result: result.clone(),
            });
    }

    pub(super) fn declare_methods(&mut self, item: &TomeItem) {
        let block = match item {
            TomeItem::Expose(inner) => return self.declare_methods(&inner.node),
            TomeItem::Impl(block) => block,
            _ => return,
        };
        if !block.generics.is_empty() {
            self.method_type_scopes.insert(site(block.span));
        }
        if self
            .declare_impl_bounds(&block.generics, block.span)
            .is_none()
        {
            return;
        }
        let Some(receiver) = self.annotation(&block.ty, block.span) else {
            return;
        };
        if block.graft.is_some() {
            let tissue = if let Ty::Named(id, _) = &receiver {
                Some(*id)
            } else {
                None
            };
            self.declare_graft_impl(block, tissue, &receiver);
            return;
        }
        let Ty::Named(id, _) = &receiver else {
            self.deferred.push(block.span);
            return;
        };
        if self.definitions[id.0].span.file != block.span.file
            || super::grafts::has_inferred_type(&receiver)
            || self
                .impl_arguments(&receiver, &receiver, block.span)
                .map_or(0, |arguments| arguments.len())
                != block.generics.len()
        {
            self.deferred.push(block.span);
            return;
        }
        self.impl_receivers
            .insert(site(block.span), receiver.clone());
        self.active_self = Some(receiver.clone());
        for rite in &block.rites {
            if let Some(previous) = self
                .methods
                .get(&id.0)
                .and_then(|rites| rites.get(&rite.name))
                .and_then(|methods| {
                    methods
                        .iter()
                        .find(|previous| self.overlapping_impl(previous, &receiver, block.span))
                })
            {
                self.type_lesion(
                    "E210",
                    rite.span,
                    format!("conflicting inherent method `{}`", rite.name),
                    Some(previous.span),
                );
                continue;
            }
            if let Some(method) = self.compile_method(rite, block.span, &receiver) {
                self.methods
                    .entry(id.0)
                    .or_default()
                    .entry(rite.name.clone())
                    .or_default()
                    .push(method);
            }
        }
        self.active_self = None;
    }

    fn compile_method(&mut self, rite: &RiteDecl, block: Span, receiver: &Ty) -> Option<Method> {
        let Some(first) = rite.params.first().filter(|param| param.name == "self") else {
            return self.defer(rite.span);
        };
        if !rite.generics.is_empty() {
            self.method_type_scopes.insert(site(rite.span));
            self.declare_impl_bounds(&rite.generics, rite.span)?;
        }
        let (params, ret) = self.rite_signature(rite)?;
        let receiver_type = match &params[0] {
            Ty::Ref { inner, .. } => inner,
            ty => ty,
        };
        if receiver_type != receiver {
            self.type_error(
                first.span,
                "expected a self, &self, or &mut self receiver".into(),
                None,
            );
            return None;
        }
        Some(Method {
            params,
            ret,
            span: rite.span,
            impl_span: block,
        })
    }

    pub(super) fn check_methods(&mut self, block: &ImplBlock) {
        let Some(receiver) = self.impl_receivers.get(&site(block.span)).cloned() else {
            return;
        };
        let id = match &receiver {
            Ty::Named(id, _) => Some(*id),
            _ => None,
        };
        self.active_self = Some(receiver);
        for rite in &block.rites {
            let method = if block.graft.is_some() {
                self.graft_implementation(block, id)
                    .and_then(|implementation| implementation.methods.get(&rite.name))
            } else {
                id.and_then(|id| self.methods.get(&id.0))
                    .and_then(|rites| rites.get(&rite.name))
                    .and_then(|methods| methods.iter().find(|method| method.span == rite.span))
            };
            let Some(method) = method else { continue };
            if method.span == rite.span {
                let (params, ret) = (method.params.clone(), method.ret.clone());
                self.method_declarations.insert(
                    site(rite.span),
                    Ty::Function(params.clone(), Box::new(ret.clone())),
                );
                self.rite_body(rite, params, &ret);
            }
        }
        self.active_self = None;
    }

    fn method_completions(
        &mut self,
        receiver: &Ty,
        writable: bool,
        by_value: bool,
        span: Span,
    ) -> Vec<(String, Ty)> {
        let names = if let Ty::Parameter { owner, name } = receiver {
            if let Some(super::bounds::Bound::Graft(graft, _)) = self.bound(*owner, name) {
                self.grafts
                    .get(&graft.0)
                    .into_iter()
                    .flat_map(|contract| contract.methods.keys().cloned())
                    .collect()
            } else {
                self.graft_method_names(receiver)
            }
        } else {
            self.graft_method_names(receiver)
        };

        names
            .into_iter()
            .filter_map(|name| {
                let (method, replacements) = self.lookup_method(receiver, &name, span)?;
                let mut params = method.params.into_iter();
                let self_type = params.next()?;
                match self_type {
                    Ty::Ref { mutable: true, .. } if !writable => return None,
                    Ty::Ref { .. } => {}
                    _ if !by_value => return None,
                    _ => {}
                }
                let signature = Ty::Function(params.collect(), Box::new(method.ret));
                let signature =
                    substitute(&signature, &mut |owner| replacements.get(&owner.0).cloned());
                Some((name, signature))
            })
            .collect()
    }

    fn capture_method_completions(&mut self, receiver: Option<Place>, span: Span) {
        let matches = receiver.map_or_else(Vec::new, |receiver| {
            let original = receiver.ty.clone();
            let receiver = receiver.auto_deref();
            self.method_completions(
                &receiver.ty,
                receiver.is_writable(),
                original == receiver.ty,
                span,
            )
        });
        if let Some(probe) = &mut self.method_probe {
            probe.matches = Some(matches);
        }
    }

    pub(super) fn method_call(
        &mut self,
        expression: &Expr,
        receiver: &Expr,
        name: &str,
        args: &[Expr],
        span: Span,
        ret: Option<&Ty>,
    ) -> Option<Ty> {
        let receiver = self.place_base(receiver, span, ret);
        if self
            .method_probe
            .as_ref()
            .is_some_and(|probe| probe.file == span.file && probe.marker == name)
        {
            self.capture_method_completions(receiver, span);
            return None;
        }
        let args = args
            .iter()
            .map(|arg| self.expr(arg, span, ret))
            .collect::<Option<Vec<_>>>();
        let receiver = receiver?;
        let original = receiver.ty.clone();
        let receiver = receiver.auto_deref();
        // A program's own method on a number comes before the built-in one.
        let is_own = matches!(receiver.ty, Ty::Int | Ty::Float)
            && self.graft_method_names(&receiver.ty).contains(name);
        let builtin = super::collections::method(&receiver.ty, name).filter(|_| !is_own);
        if let Some((mode, signature)) = builtin {
            if mode == MethodReceiver::Mutable && !receiver.is_writable() {
                self.type_error(
                    span,
                    format!("method `{name}` requires a mutable receiver"),
                    receiver.origin,
                );
                return None;
            }
            let result = self.check_call(&signature, args?, span, None)?;
            self.record_method_call(span, name, &receiver.ty, mode, &result);
            return Some(result);
        }
        let (method, mut replacements) = self.lookup_method(&receiver.ty, name, span)?;
        let (adjusted, mode) = if let Ty::Ref { mutable, .. } = method.params[0] {
            if mutable && !receiver.is_writable() {
                self.type_error(
                    span,
                    format!("method `{name}` requires a mutable receiver"),
                    receiver.origin.or(Some(method.span)),
                );
                return None;
            }
            (
                Ty::Ref {
                    mutable,
                    inner: Box::new(receiver.ty.clone()),
                },
                if mutable {
                    MethodReceiver::Mutable
                } else {
                    MethodReceiver::Shared
                },
            )
        } else {
            (original, MethodReceiver::Value)
        };
        let actual = std::iter::once(adjusted).chain(args?).collect();
        let signature = substitute(
            &Ty::Function(method.params, Box::new(method.ret)),
            &mut |owner| {
                if self.definitions[owner.0].span == method.span {
                    Some(
                        replacements
                            .entry(owner.0)
                            .or_insert_with(|| self.solver.fresh())
                            .clone(),
                    )
                } else {
                    replacements.get(&owner.0).cloned()
                }
            },
        );
        let result = self.check_call(&signature, actual, span, Some(method.span))?;
        let id = super::expression_id(expression);
        self.method_targets.insert(id, method.span);
        if let Ty::Parameter { owner, name } = &receiver.ty {
            if let Some(super::bounds::Bound::Graft(graft, arguments)) = self.bound(*owner, name) {
                self.graft_calls.insert(id, (graft, arguments));
            }
        }
        for (&index, argument) in &replacements {
            let definition = &self.definitions[index];
            if definition.span == method.span {
                if let Some(bound) = self.bound(SymbolId(index), &definition.name) {
                    self.obligations.push(super::bounds::Obligation {
                        ty: argument.clone(),
                        bound: bound.apply_impl(&replacements),
                        span,
                    });
                }
            }
        }
        self.record_method_call(span, name, &receiver.ty, mode, &result);
        Some(result)
    }

    fn lookup_method(
        &mut self,
        receiver: &Ty,
        name: &str,
        span: Span,
    ) -> Option<(Method, BTreeMap<usize, Ty>)> {
        match receiver {
            Ty::Named(id, _) => self.nominal_method(*id, receiver, name, span),
            Ty::Parameter {
                owner,
                name: parameter,
            } if self.has_graft_bound(*owner, parameter) => Some((
                self.bound_method(*owner, parameter, receiver, name, span)?,
                BTreeMap::new(),
            )),
            _ => self.graft_method(receiver, name, span),
        }
    }

    fn nominal_method(
        &mut self,
        id: SymbolId,
        receiver: &Ty,
        name: &str,
        span: Span,
    ) -> Option<(Method, BTreeMap<usize, Ty>)> {
        if let Some(methods) = self.methods.get(&id.0).and_then(|rites| rites.get(name)) {
            for method in methods {
                let pattern = &self.impl_receivers[&site(method.impl_span)];
                if let Some(arguments) = self.impl_arguments(pattern, receiver, method.impl_span) {
                    if self.satisfy_impl_arguments(&arguments, &mut Vec::new()) {
                        return Some((method.clone(), arguments));
                    }
                }
            }
        }
        self.graft_method(receiver, name, span)
    }

    fn overlapping_impl(&self, previous: &Method, receiver: &Ty, span: Span) -> bool {
        let previous_receiver = &self.impl_receivers[&site(previous.impl_span)];
        self.overlapping_receivers(previous_receiver, previous.impl_span, receiver, span)
    }

    pub(super) fn overlapping_receivers(
        &self,
        previous: &Ty,
        previous_span: Span,
        receiver: &Ty,
        span: Span,
    ) -> bool {
        let mut solver = Solver::default();
        let mut freshen = |ty, owner_span| {
            // A receiver that leaves out its arguments has variables of the
            // project's solver, which mean nothing to this one.
            let open = self.solver.generalize(ty, &[], BindingMode::Generalizable);
            let ty = solver.instantiate(&open);
            let mut replacements = BTreeMap::new();
            substitute(&ty, &mut |owner| {
                (self.definitions[owner.0].span == owner_span).then(|| {
                    replacements
                        .entry(owner.0)
                        .or_insert_with(|| solver.fresh())
                        .clone()
                })
            })
        };
        let known = freshen(previous, previous_span);
        let candidate = freshen(receiver, span);
        solver.unify(&known, &candidate).is_ok()
    }
}

pub(super) fn substitute(ty: &Ty, replacement: &mut impl FnMut(SymbolId) -> Option<Ty>) -> Ty {
    if let Ty::Parameter { owner, .. } = ty {
        if let Some(value) = replacement(*owner) {
            return value;
        }
    }
    ty.map_children(|child| substitute(child, replacement))
}
