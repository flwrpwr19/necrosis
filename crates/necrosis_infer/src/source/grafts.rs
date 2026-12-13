//! Contracts and dispatch for concrete graft implementations.

use std::collections::{BTreeMap, BTreeSet};

use necrosis_diags::{FileId, Span};
use necrosis_resolve::{query::SymbolKind, SymbolId, Target};
use necrosis_syntax::{ImplBlock, RiteDecl, TomeItem, Type};

use super::{
    bounds::{Bound, Obligation},
    methods::{substitute, Method},
    site, specialize, Checker, Inferred,
};
use crate::Ty;

#[derive(Clone)]
pub(super) struct Contract {
    pub(super) span: Span,
    pub(super) methods: BTreeMap<String, (Ty, Span)>,
    pub(super) generics: Vec<String>,
    pub(super) associated: Vec<String>,
}

pub(super) struct Implementation {
    pub(super) span: Span,
    pub(super) methods: BTreeMap<String, Method>,
    receiver: Ty,
    arguments: Vec<Ty>,
    associated: BTreeMap<String, Ty>,
}

#[derive(Debug)]
pub(super) struct NativeWitness {
    graft: SymbolId,
    file: FileId,
    receiver: Ty,
    arguments: Vec<Ty>,
    methods: BTreeMap<String, Span>,
    associated: BTreeMap<String, Ty>,
}

impl Inferred {
    /// Method body from a unique concrete graft witness.
    #[must_use]
    pub fn graft_witness_method(
        &self,
        graft: SymbolId,
        receiver: &Ty,
        arguments: &[Ty],
        file: FileId,
        name: &str,
    ) -> Option<Span> {
        self.graft_witness(graft, receiver, arguments, file)?
            .methods
            .get(name)
            .copied()
    }

    /// Associated tissue from a unique concrete graft witness.
    #[must_use]
    pub fn graft_witness_associated(
        &self,
        graft: SymbolId,
        receiver: &Ty,
        arguments: &[Ty],
        file: FileId,
        name: &str,
    ) -> Option<&Ty> {
        self.graft_witness(graft, receiver, arguments, file)?
            .associated
            .get(name)
    }

    fn graft_witness(
        &self,
        graft: SymbolId,
        receiver: &Ty,
        arguments: &[Ty],
        file: FileId,
    ) -> Option<&NativeWitness> {
        let mut matches = self.native_witnesses.iter().filter(|witness| {
            witness.graft == graft
                && &witness.receiver == receiver
                && witness.arguments == arguments
        });
        let mut local = matches.clone().filter(|witness| witness.file == file);
        if let Some(witness) = local.next() {
            return local.next().is_none().then_some(witness);
        }
        let witness = matches.next()?;
        matches.next().is_none().then_some(witness)
    }

    /// The checked `Iterator::next` implementation for a custom for-loop.
    #[must_use]
    pub fn iterator_target(&self, span: Span) -> Option<Span> {
        self.iterator_targets.get(&site(span)).copied()
    }
}

impl<'a> Checker<'a> {
    pub(super) fn native_witnesses(&self) -> Vec<NativeWitness> {
        self.graft_impls
            .values()
            .flat_map(BTreeMap::iter)
            .flat_map(|(&graft, implementations)| {
                implementations
                    .iter()
                    .map(move |implementation| NativeWitness {
                        graft: SymbolId(graft),
                        file: implementation.span.file,
                        receiver: self.solver.normalize(&implementation.receiver),
                        arguments: implementation
                            .arguments
                            .iter()
                            .map(|ty| self.solver.normalize(ty))
                            .collect(),
                        methods: implementation
                            .methods
                            .iter()
                            .map(|(name, method)| (name.clone(), method.span))
                            .collect(),
                        associated: implementation
                            .associated
                            .iter()
                            .map(|(name, ty)| (name.clone(), self.solver.normalize(ty)))
                            .collect(),
                    })
            })
            .collect()
    }
    pub(super) fn iterator_item(&mut self, receiver: &Ty, span: Span) -> Option<Ty> {
        let mut candidates: Vec<_> = self
            .graft_candidates(receiver)
            .flat_map(BTreeMap::iter)
            .filter(|(&graft, _)| self.definitions[graft].name == "Iterator")
            .flat_map(|(_, implementations)| implementations)
            .filter_map(|implementation| {
                if !implementation.arguments.is_empty() {
                    return None;
                }
                let method = implementation.methods.get("next")?;
                let [Ty::Ref { mutable: true, .. }] = method.params.as_slice() else {
                    return None;
                };
                let Ty::Option(item) = &method.ret else {
                    return None;
                };
                let replacements =
                    self.applicable_arguments(implementation, receiver, &mut Vec::new())?;
                Some((
                    method.span,
                    substitute(item, &mut |owner| replacements.get(&owner.0).cloned()),
                ))
            })
            .collect();
        if candidates
            .iter()
            .any(|(method, _)| method.file == span.file)
        {
            candidates.retain(|(method, _)| method.file == span.file);
        }
        let [(method, item)] = candidates.as_slice() else {
            if candidates.is_empty() {
                return self.defer(span);
            }
            self.type_lesion(
                "E212",
                span,
                "multiple Iterator implementations apply".into(),
                None,
            );
            self.lesions.last_mut()?.reckoning =
                candidates.into_iter().map(|(span, _)| span).collect();
            return None;
        };
        self.iterator_targets.insert(site(span), *method);
        Some(item.clone())
    }
    pub(super) fn register_graft(&mut self, item: &'a TomeItem, span: Span) {
        match item {
            TomeItem::Expose(inner) => self.register_graft(&inner.node, span),
            TomeItem::Graft(decl) => {
                if let Some(id) = self.declaration(&decl.name, span) {
                    self.graft_headers.insert(id.0, decl);
                }
            }
            _ => {}
        }
    }

    pub(super) fn implements_graft(
        &self,
        ty: &Ty,
        graft: SymbolId,
        args: &[Ty],
        visiting: &mut Vec<(Ty, Bound)>,
    ) -> bool {
        self.graft_candidates(ty)
            .filter_map(|impls| impls.get(&graft.0))
            .flatten()
            .any(|implementation| {
                let Some(replacements) = self.applicable_arguments(implementation, ty, visiting)
                else {
                    return false;
                };
                implementation
                    .arguments
                    .iter()
                    .zip(args)
                    .all(|(pattern, actual)| {
                        substitute(pattern, &mut |owner| replacements.get(&owner.0).cloned())
                            == *actual
                    })
            })
    }

    fn graft_candidates(
        &self,
        ty: &Ty,
    ) -> impl Iterator<Item = &BTreeMap<usize, Vec<Implementation>>> {
        let nominal = match ty {
            Ty::Named(id, _) => self.graft_impls.get(&Some(id.0)),
            _ => None,
        };
        nominal.into_iter().chain(self.graft_impls.get(&None))
    }

    fn applicable_arguments(
        &self,
        implementation: &Implementation,
        receiver: &Ty,
        visiting: &mut Vec<(Ty, Bound)>,
    ) -> Option<BTreeMap<usize, Ty>> {
        let replacements =
            self.impl_arguments(&implementation.receiver, receiver, implementation.span)?;
        self.satisfy_impl_arguments(&replacements, visiting)
            .then_some(replacements)
    }

    pub(super) fn satisfy_impl_arguments(
        &self,
        replacements: &BTreeMap<usize, Ty>,
        visiting: &mut Vec<(Ty, Bound)>,
    ) -> bool {
        for (&id, argument) in replacements {
            if let Some(bound) = self.bound(SymbolId(id), &self.definitions[id].name) {
                if !self.supports_bound_inner(argument, &bound.apply_impl(replacements), visiting) {
                    return false;
                }
            }
        }
        true
    }

    pub(super) fn declare_graft(&mut self, item: &TomeItem, span: Span) {
        let decl = match item {
            TomeItem::Expose(inner) => return self.declare_graft(&inner.node, span),
            TomeItem::Graft(decl) => decl,
            _ => return,
        };
        let Some(owner) = self.declaration(&decl.name, span) else {
            return;
        };
        let self_ty = Ty::Parameter {
            owner,
            name: "Self".into(),
        };
        let generics = decl
            .generics
            .iter()
            .map(|param| param.name.clone())
            .collect::<Vec<_>>();
        self.generic_names.insert(
            owner.0,
            generics
                .iter()
                .chain(&decl.associated_types)
                .cloned()
                .collect(),
        );
        self.active_generic_owner = Some(owner);
        if self
            .declare_bounds(owner, &decl.generics, decl.span)
            .is_none()
        {
            self.active_generic_owner = None;
            return;
        }
        self.active_self = Some(self_ty.clone());
        let mut entries = BTreeMap::new();
        for rite in &decl.items {
            let Some(first) = rite.params.first().filter(|param| param.name == "self") else {
                self.deferred.push(rite.span);
                continue;
            };
            if let Some((_, previous)) = entries.get(&rite.name) {
                self.type_lesion(
                    "E211",
                    rite.span,
                    format!("duplicate graft rite `{}`", rite.name),
                    Some(*previous),
                );
                continue;
            }
            let Some((params, mut ret)) =
                self.parameter_signature(&rite.params, rite.ret.as_ref(), rite.span)
            else {
                continue;
            };
            let receiver = match &params[0] {
                Ty::Ref { inner, .. } => inner,
                ty => ty,
            };
            if receiver != &self_ty {
                self.type_lesion(
                    "E211",
                    first.span,
                    "expected a self, &self, or &mut self receiver".into(),
                    Some(decl.span),
                );
                continue;
            }
            if decl.associated_types.as_slice() == ["Item"]
                && matches!(&ret, Ty::Option(inner) if matches!(inner.as_ref(), Ty::Var(_)))
            {
                ret = Ty::Option(Box::new(Ty::Parameter {
                    owner,
                    name: "Item".into(),
                }));
            }
            let signature = Ty::Function(params, Box::new(ret));
            if has_inferred_type(&signature) {
                self.deferred.push(rite.span);
                continue;
            }
            entries.insert(rite.name.clone(), (signature, rite.span));
        }
        self.active_self = None;
        self.active_generic_owner = None;
        if entries.len() == decl.items.len() {
            self.grafts.insert(
                owner.0,
                Contract {
                    span: decl.span,
                    methods: entries,
                    generics,
                    associated: decl.associated_types.clone(),
                },
            );
        }
    }

    fn impl_graft_target(&self, block: &ImplBlock) -> Option<SymbolId> {
        let Type::Named { path, .. } = block.graft.as_ref()? else {
            return None;
        };
        match self.target(path, block.span) {
            Some(Target::Symbol(id)) => Some(id),
            _ => None,
        }
    }

    pub(super) fn declare_graft_impl(
        &mut self,
        block: &ImplBlock,
        tissue: Option<SymbolId>,
        receiver: &Ty,
    ) {
        let Some(graft) = self.impl_graft_target(block) else {
            self.deferred.push(block.span);
            return;
        };
        let definition = &self.definitions[graft.0];
        if definition.kind != Some(SymbolKind::Graft) {
            self.type_lesion(
                "E211",
                block.span,
                format!("`{}` is not a graft", definition.name),
                Some(definition.span),
            );
            return;
        }
        let Some(contract) = self.grafts.get(&graft.0).cloned() else {
            self.deferred.push(block.span);
            return;
        };
        let previous = self
            .graft_impls
            .values()
            .filter_map(|impls| impls.get(&graft.0))
            .flatten()
            .find(|previous| {
                previous.span.file == block.span.file
                    && self.overlapping_receivers(
                        &previous.receiver,
                        previous.span,
                        receiver,
                        block.span,
                    )
            })
            .map(|implementation| implementation.span);
        if let Some(previous) = previous {
            self.type_lesion(
                "E210",
                block.span,
                format!("conflicting implementation of graft `{}`", definition.name),
                Some(previous),
            );
            return;
        }
        self.active_self = Some(receiver.clone());
        let replacements = self.graft_replacements(block, &contract, receiver);
        let Some(replacements) = replacements else {
            self.active_self = None;
            return;
        };
        let arguments = contract
            .generics
            .iter()
            .map(|name| replacements[name].clone())
            .collect();
        let associated = contract
            .associated
            .iter()
            .map(|name| (name.clone(), replacements[name].clone()))
            .collect();
        let replacements = replacements
            .iter()
            .map(|(name, ty)| (name.as_str(), ty.clone()))
            .collect();
        self.check_graft_arguments(graft, &contract, &replacements, block.span);
        let methods = self.graft_rites(block, graft, &contract, &replacements);
        self.active_self = None;
        self.impl_receivers
            .insert(site(block.span), receiver.clone());
        self.graft_impls
            .entry(tissue.map(|id| id.0))
            .or_default()
            .entry(graft.0)
            .or_default()
            .push(Implementation {
                span: block.span,
                methods,
                receiver: receiver.clone(),
                arguments,
                associated,
            });
    }

    fn check_graft_arguments(
        &mut self,
        graft: SymbolId,
        contract: &Contract,
        replacements: &BTreeMap<&str, Ty>,
        span: Span,
    ) {
        for parameter in &contract.generics {
            if let Some(bound) = self.bound(graft, parameter) {
                self.obligations.push(Obligation {
                    ty: replacements[parameter.as_str()].clone(),
                    bound: bound.specialize(graft, replacements),
                    span,
                });
            }
        }
    }

    fn graft_rites(
        &mut self,
        block: &ImplBlock,
        graft: SymbolId,
        contract: &Contract,
        replacements: &BTreeMap<&str, Ty>,
    ) -> BTreeMap<String, Method> {
        let mut methods = BTreeMap::new();
        let mut seen = BTreeMap::new();
        for rite in &block.rites {
            let Some((expected, origin)) = contract.methods.get(&rite.name) else {
                self.type_lesion(
                    "E211",
                    rite.span,
                    format!("rite `{}` is not declared by the graft", rite.name),
                    Some(contract.span),
                );
                continue;
            };
            if let Some(&previous) = seen.get(&rite.name) {
                self.type_lesion(
                    "E210",
                    rite.span,
                    format!("conflicting graft method `{}`", rite.name),
                    Some(previous),
                );
                continue;
            }
            seen.insert(rite.name.clone(), rite.span);
            let expected = specialize(expected, graft, replacements);
            if let Some(method) = self.check_graft_rite(rite, block.span, &expected, *origin) {
                methods.insert(rite.name.clone(), method);
            }
        }
        for (name, (_, origin)) in &contract.methods {
            if !seen.contains_key(name) {
                self.type_lesion(
                    "E211",
                    block.span,
                    format!("missing graft rite `{name}`"),
                    Some(*origin),
                );
            }
        }
        methods
    }

    pub(super) fn associated_value(
        &self,
        receiver: &Ty,
        graft: SymbolId,
        args: &[Ty],
        name: &str,
        span: Span,
    ) -> Option<Result<Ty, ()>> {
        let mut candidates = self
            .graft_candidates(receiver)
            .filter_map(|impls| impls.get(&graft.0))
            .flatten()
            .filter_map(|implementation| {
                let replacements =
                    self.applicable_arguments(implementation, receiver, &mut Vec::new())?;
                let mut replace = |owner: SymbolId| replacements.get(&owner.0).cloned();
                if !implementation
                    .arguments
                    .iter()
                    .zip(args)
                    .all(|(pattern, actual)| substitute(pattern, &mut replace) == *actual)
                {
                    return None;
                }
                let ty = substitute(implementation.associated.get(name)?, &mut replace);
                Some((implementation.span.file, ty))
            })
            .collect::<Vec<_>>();
        if candidates.iter().any(|(file, _)| *file == span.file) {
            candidates.retain(|(file, _)| *file == span.file);
        }
        let (_, first) = candidates.first()?;
        Some(if candidates.iter().all(|(_, ty)| ty == first) {
            Ok(first.clone())
        } else {
            Err(())
        })
    }

    fn graft_replacements(
        &mut self,
        block: &ImplBlock,
        contract: &Contract,
        receiver: &Ty,
    ) -> Option<BTreeMap<String, Ty>> {
        let Some(Type::Named { args, .. }) = &block.graft else {
            return None;
        };
        if args.len() != contract.generics.len() {
            self.type_lesion(
                "E211",
                block.span,
                format!("graft expects {} type argument(s)", contract.generics.len()),
                Some(contract.span),
            );
            return None;
        }
        let mut replacements = BTreeMap::from([("Self".into(), receiver.clone())]);
        for (name, arg) in contract.generics.iter().zip(args) {
            replacements.insert(name.clone(), self.annotation(arg, block.span)?);
        }
        let before = self.lesions.len();
        for associated in &block.associated_types {
            if !contract.associated.contains(&associated.name)
                || replacements.contains_key(&associated.name)
            {
                self.type_lesion(
                    "E211",
                    associated.span,
                    format!("invalid associated tissue `{}`", associated.name),
                    Some(contract.span),
                );
                continue;
            }
            let ty = self.annotation(&associated.ty, associated.span)?;
            self.associated_types
                .insert((site(associated.span), associated.name.clone()), ty.clone());
            replacements.insert(associated.name.clone(), ty);
        }
        for name in &contract.associated {
            if !replacements.contains_key(name) {
                self.type_lesion(
                    "E211",
                    block.span,
                    format!("missing associated tissue `{name}`"),
                    Some(contract.span),
                );
            }
        }
        (before == self.lesions.len()).then_some(replacements)
    }

    fn check_graft_rite(
        &mut self,
        rite: &RiteDecl,
        block: Span,
        expected: &Ty,
        origin: Span,
    ) -> Option<Method> {
        if !rite.generics.is_empty() {
            self.type_lesion(
                "E211",
                rite.span,
                format!(
                    "graft rite `{}` does not declare type parameters",
                    rite.name
                ),
                Some(origin),
            );
            return None;
        }
        if rite.params.first().map(|param| param.name.as_str()) != Some("self") {
            self.type_lesion(
                "E211",
                rite.span,
                format!("graft rite `{}` requires a self receiver", rite.name),
                Some(origin),
            );
            return None;
        }
        let (params, ret) = self.rite_signature(rite)?;
        let signature = Ty::Function(params.clone(), Box::new(ret.clone()));
        if has_inferred_type(&signature) {
            return self.defer(rite.span);
        }
        if &signature != expected {
            self.type_lesion(
                "E211",
                rite.span,
                format!(
                    "graft rite `{}` expects `{expected}`, found `{signature}`",
                    rite.name
                ),
                Some(origin),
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

    pub(super) fn graft_implementation(
        &self,
        block: &ImplBlock,
        tissue: Option<SymbolId>,
    ) -> Option<&Implementation> {
        let graft = self.impl_graft_target(block)?;
        self.graft_impls
            .get(&tissue.map(|id| id.0))?
            .get(&graft.0)?
            .iter()
            .find(|implementation| implementation.span == block.span)
    }

    pub(super) fn graft_method_names(&self, receiver: &Ty) -> BTreeSet<String> {
        self.graft_candidates(receiver)
            .flat_map(BTreeMap::values)
            .flatten()
            .filter(|implementation| {
                self.applicable_arguments(implementation, receiver, &mut Vec::new())
                    .is_some()
            })
            .flat_map(|implementation| implementation.methods.keys().cloned())
            .collect()
    }

    pub(super) fn graft_method(
        &mut self,
        receiver: &Ty,
        name: &str,
        span: Span,
    ) -> Option<(Method, BTreeMap<usize, Ty>)> {
        let candidates: Vec<_> = self
            .graft_candidates(receiver)
            .flat_map(BTreeMap::iter)
            .flat_map(|(&graft, implementations)| {
                implementations.iter().filter_map(move |implementation| {
                    Some((graft, implementation, implementation.methods.get(name)?))
                })
            })
            .filter_map(|(graft, implementation, method)| {
                let arguments =
                    self.applicable_arguments(implementation, receiver, &mut Vec::new())?;
                Some((graft, method, arguments))
            })
            .collect();
        let candidates: Vec<_> = candidates
            .iter()
            .filter(|(graft, method, _)| {
                method.span.file == span.file
                    || !candidates.iter().any(|(other_graft, other, _)| {
                        graft == other_graft && other.span.file == span.file
                    })
            })
            .collect();
        match candidates.as_slice() {
            [] => self.defer(span),
            [(_, method, arguments)] => Some(((*method).clone(), arguments.clone())),
            _ => {
                let origins: Vec<_> = candidates
                    .iter()
                    .map(|(_, method, _)| method.span)
                    .collect();
                self.type_lesion(
                    "E212",
                    span,
                    format!("multiple grafts provide method `{name}`"),
                    None,
                );
                if let Some(lesion) = self.lesions.last_mut() {
                    lesion.reckoning = origins;
                }
                None
            }
        }
    }

    pub(super) fn impl_arguments(
        &self,
        pattern: &Ty,
        actual: &Ty,
        span: Span,
    ) -> Option<BTreeMap<usize, Ty>> {
        let mut replacements = BTreeMap::new();
        self.collect_impl_arguments(pattern, actual, span, &mut replacements)?;
        let concrete = substitute(pattern, &mut |owner| replacements.get(&owner.0).cloned());
        (&concrete == actual).then_some(replacements)
    }

    fn collect_impl_arguments(
        &self,
        pattern: &Ty,
        actual: &Ty,
        span: Span,
        replacements: &mut BTreeMap<usize, Ty>,
    ) -> Option<()> {
        if let Ty::Parameter { owner, .. } = pattern {
            if self.definitions[owner.0].span == span {
                let entry = replacements
                    .entry(owner.0)
                    .or_insert_with(|| actual.clone());
                return (&*entry == actual).then_some(());
            }
        }
        if std::mem::discriminant(pattern) != std::mem::discriminant(actual) {
            return None;
        }
        for (parameter, argument) in pattern.children().zip(actual.children()) {
            self.collect_impl_arguments(parameter, argument, span, replacements)?;
        }
        Some(())
    }
}

pub(super) fn has_inferred_type(ty: &Ty) -> bool {
    matches!(ty, Ty::Var(_)) || ty.children().any(has_inferred_type)
}
