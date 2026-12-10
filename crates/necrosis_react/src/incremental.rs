use std::collections::BTreeMap;
use std::sync::Arc;

use necrosis_diags::Span;
use necrosis_infer::Inferred;
use necrosis_resolve::Resolved;
use necrosis_syntax::SurfaceDecl;

use crate::{site, Inputs, InvalidSurfaceProgram, RegionKind, Site, SurfacePlan};

#[derive(Default)]
pub struct PlanCache {
    entries: BTreeMap<Site, Entry>,
}

struct Entry {
    syntax: SurfaceDecl,
    plan: Arc<SurfacePlan>,
}

impl PlanCache {
    /// Reuse plans whose syntax and checked dependencies still match.
    ///
    /// Declaration and region spans are part of a plan's identity. A plan
    /// with shifted spans is rebuilt so diagnostics refer to the new source.
    ///
    /// # Errors
    ///
    /// Returns an error if the resolved or inferred input has semantic errors.
    pub fn lower(
        &mut self,
        resolved: &Resolved,
        inferred: &Inferred,
    ) -> Result<Vec<Arc<SurfacePlan>>, InvalidSurfaceProgram> {
        let inputs = Inputs::collect(resolved, inferred)?;
        let mut previous = std::mem::take(&mut self.entries);
        Ok(inputs
            .surfaces
            .into_iter()
            .map(|(span, surface)| {
                let key = site(span);
                let entry = previous
                    .remove(&key)
                    .filter(|entry| entry.matches(surface, inferred, &inputs.children))
                    .unwrap_or_else(|| Entry {
                        syntax: surface.clone(),
                        plan: Arc::new(SurfacePlan::new(span, surface, inferred, &inputs.children)),
                    });
                let plan = Arc::clone(&entry.plan);
                self.entries.insert(key, entry);
                plan
            })
            .collect())
    }
}

impl Entry {
    fn matches(
        &self,
        surface: &SurfaceDecl,
        inferred: &Inferred,
        children: &BTreeMap<Site, Option<Span>>,
    ) -> bool {
        self.syntax == *surface
            && self.plan.regions().iter().all(|region| {
                let span = region.span;
                (region.kind != RegionKind::Element
                    || children.get(&site(span)).copied().flatten() == region.child_surface)
                    && inferred.pulse_dependencies(span) == region.pulses
                    && inferred.derived_dependencies(span) == region.derived
                    && inferred.ambient_dependencies(span) == region.ambient
                    && inferred.has_opaque_reactive_reads(span) == region.opaque
            })
    }
}
