use std::{ops::Deref, sync::Arc};

use necrosis_diags::Span;
use necrosis_infer::{PulseDependency, PulseProjection};

use crate::{concrete, site, RegionKind, SurfacePlan};

/// Pending invalidations for one surface instance.
pub struct Frame<'a> {
    pub(super) plan: PlanRef<'a>,
    pending: Update,
    work: Vec<usize>,
}

pub(super) enum PlanRef<'a> {
    Borrowed(&'a SurfacePlan),
    Shared(Arc<SurfacePlan>),
}

impl Deref for PlanRef<'_> {
    type Target = SurfacePlan;

    fn deref(&self) -> &Self::Target {
        match self {
            Self::Borrowed(plan) => plan,
            Self::Shared(plan) => plan,
        }
    }
}

/// The deduplicated region mask for one frame.
pub struct Update {
    mask: Vec<u64>,
    layout_and_paint: bool,
}

impl Update {
    fn empty(count: usize) -> Self {
        Self {
            mask: vec![0; count.div_ceil(64)],
            layout_and_paint: false,
        }
    }

    fn insert(&mut self, id: usize) -> bool {
        let word = &mut self.mask[id / 64];
        let bit = 1 << (id % 64);
        let added = *word & bit == 0;
        *word |= bit;
        added
    }

    /// Dirty regions in source order. Derived values and local providers
    /// precede their readers.
    pub fn regions(&self) -> impl Iterator<Item = usize> + '_ {
        self.mask.iter().enumerate().flat_map(|(word, &mask)| {
            let mut bits = mask;
            std::iter::from_fn(move || {
                if bits == 0 {
                    return None;
                }
                let bit = bits.trailing_zeros() as usize;
                bits &= bits - 1;
                Some(word * 64 + bit)
            })
        })
    }

    /// Request one layout and one paint if the frame affected rendering.
    #[must_use]
    pub fn needs_layout_and_paint(&self) -> bool {
        self.layout_and_paint
    }
}

impl<'a> Frame<'a> {
    pub(super) fn new(plan: PlanRef<'a>) -> Self {
        Self {
            pending: Update::empty(plan.regions.len()),
            plan,
            work: Vec::new(),
        }
    }

    fn mark(pending: &mut Update, work: &mut Vec<usize>, plan: &SurfacePlan, region: usize) {
        if pending.insert(region) {
            work.push(region);
            pending.layout_and_paint |= matches!(
                plan.regions[region].kind,
                RegionKind::Element | RegionKind::Property | RegionKind::When
            );
        }
    }

    /// Add one pulse write. Writes may arrive repeatedly before a flush.
    pub fn queue_pulse(&mut self, write: &PulseDependency) {
        if let Some(inputs) = self.plan.pulse_inputs.get(&site(write.declaration)) {
            if concrete(&write.projections) {
                if let Some(readers) = inputs.exact.get(write.projections.as_slice()) {
                    for &region in readers {
                        Self::mark(&mut self.pending, &mut self.work, &self.plan, region);
                    }
                }
            } else {
                for (path, readers) in &inputs.exact {
                    if overlaps(path, &write.projections) {
                        for &region in readers {
                            Self::mark(&mut self.pending, &mut self.work, &self.plan, region);
                        }
                    }
                }
            }
            for &(id, index) in &inputs.broad {
                if overlaps(
                    &self.plan.regions[id].pulses[index].projections,
                    &write.projections,
                ) {
                    Self::mark(&mut self.pending, &mut self.work, &self.plan, id);
                }
            }
        }
        self.mark_opaque();
    }

    pub(super) fn reads_concrete_pulse(&self, write: &PulseDependency) -> bool {
        self.plan
            .pulse_inputs
            .get(&site(write.declaration))
            .is_some_and(|inputs| {
                inputs.exact.contains_key(write.projections.as_slice())
                    || inputs.broad.iter().any(|&(region, index)| {
                        overlaps(
                            &self.plan.regions[region].pulses[index].projections,
                            &write.projections,
                        )
                    })
            })
    }

    /// Signal that the inherited value of an ambient provider changed.
    pub fn queue_ambient(&mut self, provider: Span) {
        if let Some(readers) = self.plan.ambient_inputs.get(&site(provider)) {
            for &id in readers {
                Self::mark(&mut self.pending, &mut self.work, &self.plan, id);
            }
        }
        self.mark_opaque();
    }

    pub(super) fn mark_opaque(&mut self) {
        for &id in &self.plan.opaque {
            Self::mark(&mut self.pending, &mut self.work, &self.plan, id);
        }
    }

    pub(super) fn has_pending(&self) -> bool {
        !self.work.is_empty()
    }

    /// Take all pending invalidations and propagate them once.
    pub fn flush(&mut self) -> Update {
        while let Some(id) = self.work.pop() {
            for &reader in &self.plan.readers[id] {
                Self::mark(&mut self.pending, &mut self.work, &self.plan, reader);
            }
        }
        std::mem::replace(&mut self.pending, Update::empty(self.plan.regions.len()))
    }
}

fn overlaps(read: &[PulseProjection], write: &[PulseProjection]) -> bool {
    use PulseProjection::{AnyIndex, Index, Slice};
    for (read, write) in read.iter().zip(write) {
        match (read, write) {
            (Slice, _) | (_, Slice) => return true,
            (AnyIndex, Index(_)) | (Index(_), AnyIndex) => {}
            _ if read == write => {}
            _ => return false,
        }
    }
    read.len() == write.len()
}
