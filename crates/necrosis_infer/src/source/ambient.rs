//! Resolve ambient reads across statically nested surface instances.

use std::collections::{BTreeMap, BTreeSet};

use necrosis_diags::Span;
use necrosis_resolve::{Resolved, SymbolId, Target};
use necrosis_syntax::{Expr, SurfaceBody, SurfaceItem, TomeItem};

use super::{site, Checker, Site};
use crate::Ty;

#[derive(Default)]
pub(super) struct Ambient {
    pub(super) surface: Option<SymbolId>,
    pub(super) local: Vec<(String, Span)>,
    pub(super) types: BTreeMap<Site, Option<Ty>>,
    pub(super) reads: BTreeMap<Site, BTreeMap<String, Vec<Span>>>,
    parents: BTreeMap<usize, Vec<ChildUse>>,
    standalone: BTreeMap<usize, Span>,
}

struct ChildUse {
    parent: SymbolId,
    providers: Vec<(String, Span)>,
}

impl Ambient {
    fn sources(&self, name: &str) -> Result<Vec<Span>, Option<Span>> {
        if let Some(origin) = provider(&self.local, name) {
            return Ok(vec![origin]);
        }
        let mut pending: Vec<_> = self.surface.into_iter().collect();
        let mut visited = BTreeSet::new();
        let mut sources = BTreeMap::new();
        // Walk only the paths on which the requested name has yet to be bound.
        // A provider on an edge shadows all providers above that edge.
        while let Some(id) = pending.pop() {
            if !visited.insert(id.0) {
                continue;
            }
            if let Some(span) = self.standalone.get(&id.0) {
                return Err(Some(*span));
            }
            let parents = self.parents.get(&id.0).ok_or(None)?;
            for edge in parents {
                if let Some(span) = provider(&edge.providers, name) {
                    sources.insert(site(span), span);
                } else {
                    pending.push(edge.parent);
                }
            }
        }
        if sources.is_empty() {
            return Err(None);
        }
        Ok(sources.into_values().collect())
    }
}

fn provider(providers: &[(String, Span)], name: &str) -> Option<Span> {
    providers
        .iter()
        .rev()
        .find_map(|(key, span)| (key == name).then_some(*span))
}

impl Checker<'_> {
    pub(super) fn prepare_ambient(&mut self, resolved: &Resolved) {
        let mut child_sites = BTreeSet::new();
        for (_, parsed) in &resolved.tomes {
            for item in &parsed.tome.items {
                let mut node = &item.node;
                while let TomeItem::Expose(inner) = node {
                    node = &inner.node;
                }
                let TomeItem::Surface(surface) = node else {
                    continue;
                };
                if let Some(id) = self.declaration(&surface.name, item.span) {
                    self.ambient_children(&surface.body, id, &mut Vec::new(), &mut child_sites);
                }
            }
        }
        // Element lookup is the first occurrence at its site. A second use
        // at that same site can still be a constructor passed as an argument.
        for reference in &resolved.references {
            if let Target::Symbol(id) = reference.target {
                if self.surface_parameters.contains_key(&id.0)
                    && !child_sites.remove(&(id.0, site(reference.span)))
                {
                    self.ambient
                        .standalone
                        .entry(id.0)
                        .or_insert(reference.span);
                }
            }
        }
    }

    fn ambient_children(
        &mut self,
        body: &SurfaceBody,
        parent: SymbolId,
        providers: &mut Vec<(String, Span)>,
        child_sites: &mut BTreeSet<(usize, Site)>,
    ) {
        for item in &body.items {
            match &item.node {
                SurfaceItem::Element(element) => {
                    let name = std::slice::from_ref(&element.name);
                    if let Some(Target::Symbol(id)) = self.target(name, item.span) {
                        if self.surface_parameters.contains_key(&id.0) {
                            child_sites.insert((id.0, site(item.span)));
                            self.ambient
                                .parents
                                .entry(id.0)
                                .or_default()
                                .push(ChildUse {
                                    parent,
                                    providers: providers.clone(),
                                });
                        }
                    }
                    if let Some(body) = &element.body {
                        self.ambient_children(body, parent, providers, child_sites);
                    }
                }
                SurfaceItem::When(node) => {
                    self.ambient_children(&node.body, parent, providers, child_sites);
                }
                SurfaceItem::Ambient(node) => {
                    let ty = self.annotation(&node.ty, item.span);
                    self.ambient.types.insert(site(item.span), ty);
                    providers.push((node.name.clone(), item.span));
                    self.ambient_children(&node.body, parent, providers, child_sites);
                    providers.pop();
                }
                _ => {}
            }
        }
    }

    pub(super) fn read_ambient(&mut self, args: &[Expr], span: Span) -> Option<Ty> {
        let [Expr::Ident(name)] = args else {
            self.type_lesion(
                "E406",
                span,
                "ambient lookup expects one provider name".into(),
                None,
            );
            return None;
        };
        let sources = match self.ambient.sources(name) {
            Ok(sources) => sources,
            Err(origin) => {
                self.type_lesion(
                    "E406",
                    span,
                    format!("no ambient provider for `{name}` on a construction path"),
                    origin,
                );
                return None;
            }
        };
        let origin = sources[0];
        let ty = self
            .solver
            .normalize(self.ambient.types[&site(origin)].as_ref()?);
        for other in &sources[1..] {
            let other_ty = self
                .solver
                .normalize(self.ambient.types[&site(*other)].as_ref()?);
            if ty != other_ty {
                self.type_lesion(
                    "E406",
                    span,
                    format!(
                        "ambient providers for `{name}` disagree on type: `{ty}` and `{other_ty}`"
                    ),
                    Some(origin),
                );
                if let Some(lesion) = self.lesions.last_mut() {
                    lesion.reckoning.push(*other);
                }
                return None;
            }
        }
        if !self.reactive_read(&ty, false, span, origin) {
            return None;
        }
        self.record_ambient_reads(&sources);
        self.ambient
            .reads
            .entry(site(span))
            .or_default()
            .insert(name.clone(), sources);
        Some(ty)
    }
}
