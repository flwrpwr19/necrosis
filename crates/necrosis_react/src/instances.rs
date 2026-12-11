use std::{
    collections::{hash_map::Entry, BTreeMap, BTreeSet, HashMap},
    hash::{Hash, Hasher},
    sync::Arc,
};

use necrosis_infer::{PulseDependency, PulseProjection};

use crate::{frame::PlanRef, site, Frame, RegionKind, Site, SurfacePlan, Update};

/// A mounted surface, distinct from the source declaration it instantiates.
/// Use this ID with the runtime that mounted the surface.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct InstanceId(usize);

/// The identity shared by all bindings to one runtime pulse cell.
/// Use this ID with the runtime that created the pulse.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct PulseId(usize);

type Provider = (InstanceId, usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuntimeError {
    UnknownInstance(InstanceId),
    UnknownPulse(PulseId),
    InvalidConstructionSite,
    NonConcretePath,
    InvalidProvider,
}

struct Instance<'a> {
    frame: Frame<'a>,
    parent: Option<InstanceId>,
    children: BTreeSet<InstanceId>,
    pulses: BTreeMap<PulseId, Vec<Arc<RoutePath>>>,
    pulse_paths: HashMap<Arc<RoutePath>, PulseId>,
    ambient: BTreeMap<Site, Provider>,
    ambient_scope: BTreeMap<String, Provider>,
}

impl Instance<'_> {
    fn remove_pulse_route(&mut self, pulse: PulseId, key: &Arc<RoutePath>) -> bool {
        let paths = self.pulses.get_mut(&pulse).expect("bound pulse path");
        let index = paths
            .iter()
            .position(|path| Arc::ptr_eq(path, key))
            .expect("indexed pulse path");
        paths.swap_remove(index);
        if paths.is_empty() {
            self.pulses.remove(&pulse);
            true
        } else {
            false
        }
    }
}

#[derive(PartialEq, Eq)]
struct RoutePath(PulseDependency);

impl Hash for RoutePath {
    fn hash<H: Hasher>(&self, state: &mut H) {
        site(self.0.declaration).hash(state);
        self.0.projections.hash(state);
    }
}

/// Routing and frame coalescing shared by surface backends.
///
/// Backends bind concrete pulse cells and inherited ambient providers when
/// evaluating surface arguments. Plans and queues do not own payload values.
/// All plans in a runtime must come from the same lowering, since cross-plan
/// references use source spans from that program.
#[derive(Default)]
pub struct Runtime<'a> {
    instances: BTreeMap<InstanceId, Instance<'a>>,
    pulses: BTreeMap<PulseId, BTreeSet<InstanceId>>,
    ambient_readers: BTreeMap<Provider, BTreeSet<InstanceId>>,
    opaque: BTreeSet<InstanceId>,
    pending: BTreeSet<InstanceId>,
    next_instance: usize,
    next_pulse: usize,
}

/// Dirty regions for a display frame, ordered with ancestors before descendants.
#[derive(Default)]
pub struct Batch {
    updates: Vec<(InstanceId, Update)>,
}

/// Apply a display frame to a mounted backend tree.
pub trait FrameBackend {
    /// Recompute and apply the dirty regions in their iterator order.
    fn update(&mut self, instance: InstanceId, update: &Update);

    /// Lay out the display after all dirty instances have been updated.
    fn layout(&mut self);

    /// Paint the display after layout.
    fn paint(&mut self);
}

impl Batch {
    pub fn instances(&self) -> impl Iterator<Item = (InstanceId, &Update)> {
        self.updates.iter().map(|(id, update)| (*id, update))
    }

    /// Request one layout and one paint for the whole display.
    #[must_use]
    pub fn needs_layout_and_paint(&self) -> bool {
        self.updates
            .iter()
            .any(|(_, update)| update.needs_layout_and_paint())
    }
}

impl<'a> Runtime<'a> {
    /// Create an independent frame queue for a surface.
    ///
    /// # Errors
    /// Returns an error if the requested parent is no longer mounted.
    pub fn mount(
        &mut self,
        plan: &'a SurfacePlan,
        parent: Option<InstanceId>,
    ) -> Result<InstanceId, RuntimeError> {
        self.mount_plan(PlanRef::Borrowed(plan), parent)
    }

    /// Mount an owned plan that can outlive the compilation which created it.
    ///
    /// # Errors
    ///
    /// Returns an error if the requested parent is no longer mounted.
    pub fn mount_shared(
        &mut self,
        plan: Arc<SurfacePlan>,
        parent: Option<InstanceId>,
    ) -> Result<InstanceId, RuntimeError> {
        self.mount_plan(PlanRef::Shared(plan), parent)
    }

    fn mount_plan(
        &mut self,
        plan: PlanRef<'a>,
        parent: Option<InstanceId>,
    ) -> Result<InstanceId, RuntimeError> {
        let opaque = !plan.opaque.is_empty();
        let id = InstanceId(self.next_instance);
        if let Some(parent) = parent {
            self.instances
                .get_mut(&parent)
                .ok_or(RuntimeError::UnknownInstance(parent))?
                .children
                .insert(id);
        }
        self.next_instance += 1;
        self.instances.insert(
            id,
            Instance {
                frame: Frame::new(plan),
                parent,
                children: BTreeSet::new(),
                pulses: BTreeMap::new(),
                pulse_paths: HashMap::new(),
                ambient: BTreeMap::new(),
                ambient_scope: BTreeMap::new(),
            },
        );
        if opaque {
            self.opaque.insert(id);
        }
        Ok(id)
    }

    /// Mount a child at a region that constructs its surface. Inherit the
    /// nearest ambient provider for each name, including through intermediate
    /// surfaces that do not themselves read that provider.
    ///
    /// # Errors
    /// Returns an error if the parent is stale or the region does not
    /// construct the supplied plan.
    pub fn mount_child(
        &mut self,
        plan: &'a SurfacePlan,
        parent: InstanceId,
        region: usize,
    ) -> Result<InstanceId, RuntimeError> {
        self.mount_child_plan(PlanRef::Borrowed(plan), parent, region)
    }

    /// Mount an owned child plan at a checked construction site.
    ///
    /// # Errors
    ///
    /// Returns an error for a stale parent or an incompatible construction site.
    pub fn mount_child_shared(
        &mut self,
        plan: Arc<SurfacePlan>,
        parent: InstanceId,
        region: usize,
    ) -> Result<InstanceId, RuntimeError> {
        self.mount_child_plan(PlanRef::Shared(plan), parent, region)
    }

    fn mount_child_plan(
        &mut self,
        plan: PlanRef<'a>,
        parent: InstanceId,
        region: usize,
    ) -> Result<InstanceId, RuntimeError> {
        let owner = self
            .instances
            .get(&parent)
            .ok_or(RuntimeError::UnknownInstance(parent))?;
        let regions = owner.frame.plan.regions();
        let constructor = regions
            .get(region)
            .filter(|node| node.child_surface == Some(plan.declaration))
            .ok_or(RuntimeError::InvalidConstructionSite)?;
        let mut scope = BTreeMap::new();
        for index in std::iter::successors(constructor.parent, |&id| regions[id].parent) {
            let node = &regions[index];
            if node.kind == RegionKind::Ambient {
                scope.entry(node.label.clone()).or_insert((parent, index));
            }
        }
        for (name, &provider) in &owner.ambient_scope {
            scope.entry(name.clone()).or_insert(provider);
        }

        let bindings: Vec<_> = scope
            .values()
            .filter_map(|&(owner, region)| {
                let span = self.instances[&owner].frame.plan.regions()[region].span;
                plan.ambient_inputs
                    .contains_key(&site(span))
                    .then_some((site(span), (owner, region)))
            })
            .collect();
        let id = self.mount_plan(plan, Some(parent))?;
        let instance = mounted(&mut self.instances, id);
        instance.ambient_scope = scope;
        for (span, provider) in bindings {
            instance.ambient.insert(span, provider);
            self.ambient_readers.entry(provider).or_default().insert(id);
        }
        Ok(id)
    }

    /// Allocate an identity for a newly created runtime pulse.
    pub fn create_pulse(&mut self) -> PulseId {
        let id = PulseId(self.next_pulse);
        self.next_pulse += 1;
        self.pulses.insert(id, BTreeSet::new());
        id
    }

    /// Release a pulse and retire its bindings. Already queued work stays dirty.
    ///
    /// # Errors
    /// Returns an error for a pulse that does not exist.
    pub fn release_pulse(&mut self, pulse: PulseId) -> Result<(), RuntimeError> {
        let subscribers = self
            .pulses
            .remove(&pulse)
            .ok_or(RuntimeError::UnknownPulse(pulse))?;
        for id in subscribers {
            let instance = mounted(&mut self.instances, id);
            if let Some(paths) = instance.pulses.remove(&pulse) {
                for path in paths {
                    instance.pulse_paths.remove(&path);
                }
            }
        }
        Ok(())
    }

    /// Bind or rebind a concrete access path to a cell for future writes.
    /// The backend applies argument changes as part of rendering the instance.
    ///
    /// # Errors
    /// Returns an error for stale identities, wildcards, or slice projections.
    pub fn bind_pulse(
        &mut self,
        id: InstanceId,
        path: PulseDependency,
        pulse: PulseId,
    ) -> Result<(), RuntimeError> {
        if !self.pulses.contains_key(&pulse) {
            return Err(RuntimeError::UnknownPulse(pulse));
        }
        if !path.projections.iter().all(|part| match part {
            PulseProjection::Field(_) => true,
            PulseProjection::Index(index) => *index >= 0,
            PulseProjection::AnyIndex | PulseProjection::Slice => false,
        }) {
            return Err(RuntimeError::NonConcretePath);
        }
        let instance = self
            .instances
            .get_mut(&id)
            .ok_or(RuntimeError::UnknownInstance(id))?;
        // The plan is fixed for the instance. Opaque regions are invalidated
        // independently, so only direct readers need per-cell routes.
        if !instance.frame.reads_concrete_pulse(&path) {
            return Ok(());
        }
        let path = match instance.pulse_paths.entry(Arc::new(RoutePath(path))) {
            Entry::Vacant(entry) => {
                let key = Arc::clone(entry.key());
                entry.insert(pulse);
                key
            }
            Entry::Occupied(mut entry) => {
                let old = *entry.get();
                if old == pulse {
                    return Ok(());
                }
                let key = Arc::clone(entry.key());
                entry.insert(pulse);
                if instance.remove_pulse_route(old, &key) {
                    subscribers(&mut self.pulses, old).remove(&id);
                }
                key
            }
        };
        instance.pulses.entry(pulse).or_default().push(path);
        subscribers(&mut self.pulses, pulse).insert(id);
        Ok(())
    }

    /// Bind an inherited ambient read to a provider in an ancestor's plan.
    /// Rebinding routes future invalidations to this reader. The backend
    /// applies any immediate change to the inherited value.
    ///
    /// # Errors
    /// Returns an error for a stale instance, non-ancestor provider, or region
    /// that cannot provide ambient context to the consumer.
    pub fn bind_ambient(
        &mut self,
        consumer: InstanceId,
        ancestor: InstanceId,
        region: usize,
    ) -> Result<(), RuntimeError> {
        let source = self
            .instances
            .get(&ancestor)
            .ok_or(RuntimeError::UnknownInstance(ancestor))?;
        let span = source
            .frame
            .plan
            .regions
            .get(region)
            .filter(|node| node.kind == RegionKind::Ambient)
            .ok_or(RuntimeError::InvalidProvider)?
            .span;
        let instance = self
            .instances
            .get(&consumer)
            .ok_or(RuntimeError::UnknownInstance(consumer))?;
        let ancestors = std::iter::successors(instance.parent, |id| self.instances[id].parent);
        if !instance.frame.plan.ambient_inputs.contains_key(&site(span))
            || !ancestors.into_iter().any(|id| id == ancestor)
        {
            return Err(RuntimeError::InvalidProvider);
        }
        let provider = (ancestor, region);
        let old = mounted(&mut self.instances, consumer)
            .ambient
            .insert(site(span), provider);
        if let Some(previous) = old.filter(|previous| *previous != provider) {
            self.remove_ambient_reader(previous, consumer);
        }
        self.ambient_readers
            .entry(provider)
            .or_default()
            .insert(consumer);
        Ok(())
    }

    /// Queue changes from one runtime pulse for all its readers.
    ///
    /// # Errors
    /// Returns an error for a pulse that does not exist.
    pub fn queue_pulse(&mut self, pulse: PulseId) -> Result<(), RuntimeError> {
        let subscribers = self
            .pulses
            .get(&pulse)
            .ok_or(RuntimeError::UnknownPulse(pulse))?;
        for id in subscribers {
            let instance = mounted(&mut self.instances, *id);
            if let Some(paths) = instance.pulses.get(&pulse) {
                for path in paths {
                    instance.frame.queue_pulse(&path.0);
                }
            }
            if instance.frame.has_pending() {
                self.pending.insert(*id);
            }
        }
        for id in &self.opaque {
            mounted(&mut self.instances, *id).frame.mark_opaque();
            self.pending.insert(*id);
        }
        Ok(())
    }

    /// Flush one batch. Recomputing a provider also schedules bound descendants.
    pub fn flush(&mut self) -> Batch {
        let mut batch = Batch::default();
        // Parents mount first. An ambient edge can only enqueue a later ID.
        while let Some(id) = self.pending.pop_first() {
            let instance = mounted(&mut self.instances, id);
            let update = instance.frame.flush();
            for region in update.regions() {
                if let Some(children) = self.ambient_readers.get(&(id, region)) {
                    let span = self.instances[&id].frame.plan.regions[region].span;
                    for child in children {
                        mounted(&mut self.instances, *child)
                            .frame
                            .queue_ambient(span);
                        self.pending.insert(*child);
                    }
                }
            }
            batch.updates.push((id, update));
        }
        batch
    }

    /// Apply one coalesced snapshot, with provider updates before readers.
    /// Mounts and bindings are fixed for this batch. If a callback removes a
    /// backend node, later callbacks must tolerate its retired ID. Backends
    /// can use [`Self::flush`] to manage batch application and reconcile
    /// their mounts and bindings explicitly.
    pub fn render_frame(&mut self, backend: &mut impl FrameBackend) {
        let batch = self.flush();
        for (id, update) in batch.instances() {
            backend.update(id, update);
        }
        if batch.needs_layout_and_paint() {
            backend.layout();
            backend.paint();
        }
    }

    /// Remove an instance and its descendants, including routes and queued work.
    ///
    /// # Errors
    /// Returns an error if the instance is no longer mounted.
    pub fn unmount(&mut self, id: InstanceId) -> Result<(), RuntimeError> {
        let parent = self
            .instances
            .get(&id)
            .ok_or(RuntimeError::UnknownInstance(id))?
            .parent;
        self.remove_subtree(id, parent);
        Ok(())
    }

    fn remove_subtree(&mut self, id: InstanceId, parent: Option<InstanceId>) {
        if let Some(parent) = parent {
            mounted(&mut self.instances, parent).children.remove(&id);
        }
        let mut stack = vec![id];
        while let Some(removed) = stack.pop() {
            let instance = self.instances.remove(&removed).expect("mounted descendant");
            stack.extend(instance.children);
            for cell in instance.pulses.into_keys() {
                self.pulses
                    .get_mut(&cell)
                    .expect("bound pulse")
                    .remove(&removed);
            }
            for provider in instance.ambient.into_values() {
                self.remove_ambient_reader(provider, removed);
            }
            self.opaque.remove(&removed);
            self.pending.remove(&removed);
        }
    }

    fn remove_ambient_reader(&mut self, provider: Provider, consumer: InstanceId) {
        if let Some(readers) = self.ambient_readers.get_mut(&provider) {
            readers.remove(&consumer);
            if readers.is_empty() {
                self.ambient_readers.remove(&provider);
            }
        }
    }
}

fn mounted<'a, 'plans>(
    instances: &'a mut BTreeMap<InstanceId, Instance<'plans>>,
    id: InstanceId,
) -> &'a mut Instance<'plans> {
    instances
        .get_mut(&id)
        .expect("live instance in routing table")
}

fn subscribers(
    pulses: &mut BTreeMap<PulseId, BTreeSet<InstanceId>>,
    pulse: PulseId,
) -> &mut BTreeSet<InstanceId> {
    pulses.get_mut(&pulse).expect("live pulse in routing table")
}

#[cfg(test)]
mod tests {
    use super::*;
    use necrosis_diags::FileId;
    use necrosis_resolve::{query::Database, Module};

    #[test]
    fn unread_pulse_paths_do_not_create_routes() {
        let mut db = Database::default();
        let file = FileId(0);
        db.set_source(
            file,
            r#"surface View(read: pulse[int], spare: pulse[int]) { Text("{read}") }"#,
        );
        let resolved = db.resolve(&[Module::new(file, ["test"])]);
        let typed = necrosis_infer::infer(&resolved);
        let plans = crate::lower(&resolved, &typed).unwrap();
        let plan = &plans[0];
        let mut runtime = Runtime::default();
        let instance = runtime.mount(plan, None).unwrap();
        let cell = runtime.create_pulse();
        for &declaration in plan.parameters() {
            runtime
                .bind_pulse(
                    instance,
                    PulseDependency {
                        declaration,
                        projections: vec![],
                    },
                    cell,
                )
                .unwrap();
        }
        assert_eq!(runtime.instances[&instance].pulses[&cell].len(), 1);
        assert_eq!(runtime.instances[&instance].pulse_paths.len(), 1);

        runtime.queue_pulse(cell).unwrap();
        let batch = runtime.flush();
        assert!(batch.needs_layout_and_paint());
        runtime.release_pulse(cell).unwrap();
        assert!(runtime.instances[&instance].pulses.is_empty());
        assert!(runtime.instances[&instance].pulse_paths.is_empty());
    }
}
