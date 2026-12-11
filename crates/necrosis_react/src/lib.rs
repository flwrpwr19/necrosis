//! Typed surface dependency graphs shared by the web and desktop backends.

mod animation;
mod frame;
mod incremental;
mod instances;

use std::collections::{BTreeMap, HashMap};

use necrosis_diags::{Severity, Span};
use necrosis_infer::{Inferred, PulseDependency, PulseProjection};
use necrosis_resolve::{Resolved, Target};
use necrosis_syntax::{Expr, SurfaceBody, SurfaceDecl, SurfaceItem, TomeItem};

pub use animation::{MotionBinding, MotionProperty};
pub use frame::{Frame, Update};
pub use incremental::PlanCache;
pub use instances::{Batch, FrameBackend, InstanceId, PulseId, Runtime, RuntimeError};

/// The work associated with an invalidated region.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RegionKind {
    Derived,
    Ambient,
    Element,
    Property,
    When,
}

/// A source region. Its ID is its index in the owning surface plan.
#[derive(Debug)]
pub struct Region {
    pub span: Span,
    pub kind: RegionKind,
    pub label: String,
    /// Surrounding element, condition, or ambient block.
    pub parent: Option<usize>,
    /// Constructor declaration for a custom child element.
    pub child_surface: Option<Span>,
    pub pulses: Vec<PulseDependency>,
    pub derived: Vec<Span>,
    pub ambient: Vec<Span>,
    /// The checker could not determine all reads in this expression.
    pub opaque: bool,
}

/// A reusable plan for a single surface declaration. Each surface instance
/// owns its own frame queue and routes writes using its bound inputs.
#[derive(Debug)]
pub struct SurfacePlan {
    pub name: String,
    pub declaration: Span,
    parameters: Vec<Span>,
    regions: Vec<Region>,
    motion: Vec<MotionBinding>,
    readers: Vec<Vec<usize>>,
    pulse_inputs: BTreeMap<Site, PulseReaders>,
    ambient_inputs: BTreeMap<Site, Vec<usize>>,
    opaque: Vec<usize>,
}

#[derive(Debug, Default)]
struct PulseReaders {
    exact: HashMap<Vec<PulseProjection>, Vec<usize>>,
    broad: Vec<(usize, usize)>,
}

fn concrete(projections: &[PulseProjection]) -> bool {
    projections
        .iter()
        .all(|step| matches!(step, PulseProjection::Field(_) | PulseProjection::Index(_)))
}

impl SurfacePlan {
    #[must_use]
    pub fn parameters(&self) -> &[Span] {
        &self.parameters
    }

    #[must_use]
    pub fn regions(&self) -> &[Region] {
        &self.regions
    }

    pub fn motion(&self) -> impl Iterator<Item = &MotionBinding> {
        self.motion.iter()
    }

    #[must_use]
    pub fn frame(&self) -> Frame<'_> {
        Frame::new(frame::PlanRef::Borrowed(self))
    }
}

type Site = (u32, u32, u32);

fn site(span: Span) -> Site {
    (span.file.0, span.start, span.end)
}

/// Semantic errors prevent surface lowering.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidSurfaceProgram;

/// Lower checked surface declarations in source order.
///
/// # Errors
///
/// Returns an error when name or type checking reported an error. The
/// plan can be inspected before the native surface backend is available.
pub fn lower(
    resolved: &Resolved,
    inferred: &Inferred,
) -> Result<Vec<SurfacePlan>, InvalidSurfaceProgram> {
    let inputs = Inputs::collect(resolved, inferred)?;
    Ok(inputs
        .surfaces
        .into_iter()
        .map(|(declaration, surface)| {
            SurfacePlan::new(declaration, surface, inferred, &inputs.children)
        })
        .collect())
}

struct Inputs<'a> {
    surfaces: Vec<(Span, &'a SurfaceDecl)>,
    children: BTreeMap<Site, Option<Span>>,
}

impl<'a> Inputs<'a> {
    fn collect(resolved: &'a Resolved, inferred: &Inferred) -> Result<Self, InvalidSurfaceProgram> {
        if resolved
            .lesions
            .iter()
            .chain(&inferred.lesions)
            .any(|lesion| lesion.severity == Severity::Error)
        {
            return Err(InvalidSurfaceProgram);
        }
        let mut surfaces = Vec::new();
        for (_, parsed) in &resolved.tomes {
            for item in &parsed.tome.items {
                let mut node = &item.node;
                while let TomeItem::Expose(inner) = node {
                    node = &inner.node;
                }
                if let TomeItem::Surface(surface) = node {
                    surfaces.push((item.span, surface));
                }
            }
        }
        let declarations: BTreeMap<_, _> = surfaces
            .iter()
            .map(|(span, _)| (site(*span), *span))
            .collect();
        let mut children = BTreeMap::new();
        for reference in &resolved.references {
            // Element lookup is the first resolved reference at its site.
            children.entry(site(reference.span)).or_insert_with(|| {
                let Target::Symbol(id) = reference.target else {
                    return None;
                };
                declarations
                    .get(&site(resolved.definitions[id.0].span))
                    .copied()
            });
        }
        Ok(Self { surfaces, children })
    }
}

impl SurfacePlan {
    fn new(
        declaration: Span,
        surface: &SurfaceDecl,
        inferred: &Inferred,
        children: &BTreeMap<Site, Option<Span>>,
    ) -> Self {
        let mut regions = Vec::new();
        let mut motion = Vec::new();
        lower_body(
            &surface.body,
            None,
            inferred,
            children,
            &mut regions,
            &mut motion,
        );
        let mut plan = Self {
            name: surface.name.clone(),
            declaration,
            parameters: surface.params.iter().map(|param| param.span).collect(),
            readers: vec![Vec::new(); regions.len()],
            pulse_inputs: BTreeMap::new(),
            ambient_inputs: BTreeMap::new(),
            opaque: Vec::new(),
            regions,
            motion,
        };
        plan.connect();
        plan
    }

    fn connect(&mut self) {
        let ids: BTreeMap<_, _> = self
            .regions
            .iter()
            .enumerate()
            .map(|(id, region)| (site(region.span), id))
            .collect();
        for (reader, region) in self.regions.iter().enumerate() {
            for (index, pulse) in region.pulses.iter().enumerate() {
                let readers = self
                    .pulse_inputs
                    .entry(site(pulse.declaration))
                    .or_default();
                if concrete(&pulse.projections) {
                    readers
                        .exact
                        .entry(pulse.projections.clone())
                        .or_default()
                        .push(reader);
                } else {
                    readers.broad.push((reader, index));
                }
            }
            for &span in &region.derived {
                if let Some(&input) = ids.get(&site(span)) {
                    self.readers[input].push(reader);
                }
            }
            for &provider in &region.ambient {
                // In recursive surfaces an inherited provider can share a
                // source span with a region in the reader's own plan.
                let local = ids.get(&site(provider)).filter(|&&input| {
                    std::iter::successors(region.parent, |&id| self.regions[id].parent)
                        .any(|ancestor| ancestor == input)
                });
                if let Some(&input) = local {
                    self.readers[input].push(reader);
                } else {
                    self.ambient_inputs
                        .entry(site(provider))
                        .or_default()
                        .push(reader);
                }
            }
            if region.opaque {
                self.opaque.push(reader);
            }
        }
    }
}

fn lower_body(
    body: &SurfaceBody,
    parent: Option<usize>,
    inferred: &Inferred,
    children: &BTreeMap<Site, Option<Span>>,
    regions: &mut Vec<Region>,
    motion: &mut Vec<MotionBinding>,
) {
    for item in &body.items {
        let (kind, label, body, child_surface) = match &item.node {
            SurfaceItem::Vessel(_) => continue,
            SurfaceItem::Derived(node) => (RegionKind::Derived, node.name.clone(), None, None),
            SurfaceItem::Ambient(node) => (
                RegionKind::Ambient,
                node.name.clone(),
                Some(&node.body),
                None,
            ),
            SurfaceItem::Element(node) => (
                RegionKind::Element,
                node.name.clone(),
                node.body.as_ref(),
                children.get(&site(item.span)).copied().flatten(),
            ),
            SurfaceItem::Property(node) => (RegionKind::Property, node.path.join("."), None, None),
            SurfaceItem::When(node) => (RegionKind::When, String::new(), Some(&node.body), None),
        };
        let id = regions.len();
        regions.push(Region {
            span: item.span,
            kind,
            label,
            parent,
            child_surface,
            pulses: inferred.pulse_dependencies(item.span).to_vec(),
            derived: inferred.derived_dependencies(item.span).to_vec(),
            ambient: inferred.ambient_dependencies(item.span).to_vec(),
            opaque: inferred.has_opaque_reactive_reads(item.span),
        });
        let mut record_motion = |owner, name: &str, value: &Expr| {
            if let Some(property) = MotionProperty::from_name(name) {
                motion.push(MotionBinding {
                    owner,
                    region: id,
                    property,
                    value: value.clone(),
                    span: item.span,
                });
            }
        };
        match &item.node {
            SurfaceItem::Element(element) if child_surface.is_none() => {
                for arg in &element.args {
                    if let Expr::NamedArgument(name, value) = arg {
                        record_motion(Some(id), name, value);
                    }
                }
            }
            SurfaceItem::Property(property) => {
                let owner = std::iter::successors(parent, |&id| regions[id].parent)
                    .find(|&id| regions[id].kind == RegionKind::Element);
                if let [name] = property.path.as_slice() {
                    record_motion(owner, name, &property.value);
                }
            }
            _ => {}
        }
        if let Some(body) = body {
            lower_body(body, Some(id), inferred, children, regions, motion);
        }
    }
}
