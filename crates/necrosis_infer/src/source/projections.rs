//! Associated tissues of graft-bounded parameters.

use necrosis_diags::Span;
use necrosis_resolve::SymbolId;
use necrosis_syntax::Type;

use super::{bounds::Bound, Checker};
use crate::Ty;

pub(super) struct Pending {
    projection: Ty,
    pub(super) result: Ty,
    span: Span,
}

impl Checker<'_> {
    pub(super) fn project_parameter(
        &mut self,
        local: SymbolId,
        parameter: &str,
        member: &str,
        args: &[Type],
        span: Span,
    ) -> Option<Ty> {
        let owner = self
            .active_generic_owner
            .filter(|owner| {
                self.generic_names
                    .get(&owner.0)
                    .is_some_and(|names| names.iter().any(|name| name == parameter))
            })
            .unwrap_or(local);
        if args.is_empty() {
            if let Some(Bound::Graft(graft, args)) = self.bound(owner, parameter) {
                if self.graft_headers[&graft.0]
                    .associated_types
                    .iter()
                    .any(|name| name == member)
                {
                    return Some(Ty::Projection {
                        graft,
                        receiver: Box::new(Ty::Parameter {
                            owner,
                            name: parameter.into(),
                        }),
                        args: args.into_boxed_slice(),
                        name: member.into(),
                    });
                }
            }
        }
        self.type_lesion(
            "E213",
            span,
            format!("no graft bound provides associated tissue `{parameter}::{member}`"),
            None,
        );
        None
    }

    pub(super) fn instantiate_projections(&mut self, ty: &Ty, span: Span) -> Ty {
        let ty = ty.map_children(|child| self.instantiate_projections(child, span));
        if matches!(ty, Ty::Projection { .. }) {
            let result = self.solver.fresh();
            self.projections.push(Pending {
                projection: ty,
                result: result.clone(),
                span,
            });
            result
        } else {
            ty
        }
    }

    pub(super) fn resolve_projections(&mut self, final_pass: bool) {
        loop {
            let pending = std::mem::take(&mut self.projections);
            let previous_count = pending.len();
            for entry in pending {
                if !self.resolve_projection(&entry, final_pass) {
                    self.projections.push(entry);
                }
            }
            if self.projections.is_empty() || self.projections.len() == previous_count {
                break;
            }
        }
        if final_pass {
            self.deferred
                .extend(self.projections.drain(..).map(|entry| entry.span));
        }
    }

    fn resolve_projection(&mut self, entry: &Pending, final_pass: bool) -> bool {
        let projection = self.solver.normalize(&entry.projection);
        let Ty::Projection {
            graft,
            receiver,
            args,
            name,
        } = &projection
        else {
            unreachable!("pending associated tissues store projections");
        };
        if super::grafts::has_inferred_type(&projection) {
            return false;
        }
        let associated = if matches!(
            receiver.as_ref(),
            Ty::Parameter { .. } | Ty::Projection { .. }
        ) {
            Ok(projection.clone())
        } else {
            match self.associated_value(receiver, *graft, args, name, entry.span) {
                Some(value) => value,
                None => return final_pass, // The receiver's graft obligation reports this failure.
            }
        };
        match associated {
            Ok(ty) => {
                self.check_pair(
                    Some(&ty),
                    Some(&entry.result),
                    entry.span,
                    Some(self.graft_headers[&graft.0].span),
                );
            }
            Err(()) => {
                self.type_lesion(
                    "E212",
                    entry.span,
                    format!("multiple impls provide associated tissue `{name}`"),
                    Some(self.graft_headers[&graft.0].span),
                );
            }
        }
        true
    }
}
