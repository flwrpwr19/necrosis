use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use crate::{Ty, Var};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TypeError {
    Mismatch { expected: Ty, found: Ty },
    Infinite { variable: Var, inside: Ty },
}

/// Whether the binding can generalize under the value restriction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BindingMode {
    /// An immutable, non-expansive value.
    Generalizable,
    /// A mutable or expansive binding with a shared type.
    Monomorphic,
}

/// A type with zero or more universally quantified variables.
#[derive(Debug, Clone)]
pub struct Scheme {
    body: Ty,
    quantified: BTreeSet<Var>,
}

#[derive(Clone)]
struct Cell {
    parent: Var,
    rank: u32,
    binding: Option<Ty>,
}

/// A project-local arena of unification variables. A solver owns the
/// variables it allocates. Types and schemes containing them travel together
/// with that solver.
#[derive(Default)]
pub struct Solver {
    cells: Vec<Cell>,
    undo: Vec<(Var, Cell)>,
}

impl Solver {
    pub fn fresh(&mut self) -> Ty {
        let var = Var(self.cells.len());
        self.cells.push(Cell {
            parent: var,
            rank: 0,
            binding: None,
        });
        Ty::Var(var)
    }

    fn root(&self, mut var: Var) -> Var {
        // Union by rank keeps this walk shallow. Avoid compression so only
        // semantic changes need to be recorded for rollback.
        while self.cells[var.0].parent != var {
            var = self.cells[var.0].parent;
        }
        var
    }

    fn edit(&mut self, var: Var) -> &mut Cell {
        let cell = &mut self.cells[var.0];
        self.undo.push((var, cell.clone()));
        cell
    }

    /// Replace variables with their current representatives or bindings.
    #[must_use]
    pub fn normalize(&self, ty: &Ty) -> Ty {
        if let Ty::Var(var) = ty {
            let root = self.root(*var);
            if let Some(bound) = &self.cells[root.0].binding {
                return self.normalize(bound);
            }
            Ty::Var(root)
        } else {
            ty.map_children(|child| self.normalize(child))
        }
    }

    /// Constrain two types to match. Revert changes made by this constraint
    /// if any component fails to unify.
    ///
    /// # Errors
    ///
    /// Returns a mismatch or an occurs-check error with the conflicting types.
    pub fn unify(&mut self, expected: &Ty, found: &Ty) -> Result<(), TypeError> {
        let result = self.constrain(expected, found);
        if result.is_err() {
            for (var, previous) in self.undo.drain(..).rev() {
                self.cells[var.0] = previous;
            }
        } else {
            self.undo.clear();
        }
        result
    }

    fn constrain(&mut self, expected: &Ty, found: &Ty) -> Result<(), TypeError> {
        let expected = self.head(expected);
        let found = self.head(found);
        match (expected.as_ref(), found.as_ref()) {
            (Ty::Var(a), Ty::Var(b)) => {
                self.union(*a, *b);
                Ok(())
            }
            (Ty::Var(var), ty) | (ty, Ty::Var(var)) => self.bind(*var, ty),
            (Ty::Tuple(a), Ty::Tuple(b)) if a.len() == b.len() => self.constrain_list(a, b),
            (Ty::Named(id, a), Ty::Named(other, b)) if id == other && a.len() == b.len() => {
                self.constrain_list(a, b)
            }
            (
                Ty::Projection {
                    graft,
                    receiver,
                    args,
                    name,
                },
                Ty::Projection {
                    graft: other,
                    receiver: base,
                    args: others,
                    name: member,
                },
            ) if graft == other && name == member && args.len() == others.len() => {
                self.constrain_list(args, others)?;
                self.constrain(receiver, base)
            }
            (Ty::Function(a, ret), Ty::Function(b, other)) if a.len() == b.len() => {
                self.constrain_list(a, b)?;
                self.constrain(ret, other)
            }
            (Ty::Array(a, n), Ty::Array(b, m)) if n == m => self.constrain(a, b),
            (
                Ty::Ref {
                    inner: a,
                    mutable: left,
                },
                Ty::Ref {
                    inner: b,
                    mutable: right,
                },
            ) if left == right => self.constrain(a, b),
            (Ty::Result(ok, err), Ty::Result(other_ok, other_err))
            | (Ty::Map(ok, err), Ty::Map(other_ok, other_err)) => {
                self.constrain(ok, other_ok)?;
                self.constrain(err, other_err)
            }
            (Ty::Option(a), Ty::Option(b))
            | (Ty::Vec(a), Ty::Vec(b))
            | (Ty::Set(a), Ty::Set(b))
            | (Ty::Queue(a), Ty::Queue(b))
            | (Ty::Range(a), Ty::Range(b))
            | (Ty::Pulse(a), Ty::Pulse(b))
            | (Ty::Slice(a), Ty::Slice(b))
            | (Ty::Owned(a), Ty::Owned(b)) => self.constrain(a, b),
            _ if expected == found => Ok(()),
            _ => Err(TypeError::Mismatch {
                expected: self.normalize(&expected),
                found: self.normalize(&found),
            }),
        }
    }

    fn constrain_list(&mut self, expected: &[Ty], found: &[Ty]) -> Result<(), TypeError> {
        expected
            .iter()
            .zip(found)
            .try_for_each(|(a, b)| self.constrain(a, b))
    }

    fn head<'a>(&self, ty: &'a Ty) -> Cow<'a, Ty> {
        if let Ty::Var(var) = ty {
            let root = self.root(*var);
            Cow::Owned(self.cells[root.0].binding.clone().unwrap_or(Ty::Var(root)))
        } else {
            Cow::Borrowed(ty)
        }
    }

    fn union(&mut self, a: Var, b: Var) {
        if a == b {
            return;
        }
        let (mut parent, mut child) = (a, b);
        if self.cells[parent.0].rank < self.cells[child.0].rank {
            std::mem::swap(&mut parent, &mut child);
        }
        self.edit(child).parent = parent;
        if self.cells[parent.0].rank == self.cells[child.0].rank {
            self.edit(parent).rank += 1;
        }
    }

    fn bind(&mut self, var: Var, ty: &Ty) -> Result<(), TypeError> {
        if self.occurs(var, ty) {
            return Err(TypeError::Infinite {
                variable: var,
                inside: self.normalize(ty),
            });
        }
        self.edit(var).binding = Some(ty.clone());
        Ok(())
    }

    fn occurs(&self, needle: Var, ty: &Ty) -> bool {
        if let Ty::Var(var) = ty {
            let root = self.root(*var);
            root == needle
                || self.cells[root.0]
                    .binding
                    .as_ref()
                    .is_some_and(|bound| self.occurs(needle, bound))
        } else {
            ty.children().any(|child| self.occurs(needle, child))
        }
    }

    /// Quantify free variables absent from the environment. The caller supplies
    /// the environment's free monotypes and the binding's value restriction.
    #[must_use]
    pub fn generalize(&self, ty: &Ty, environment: &[Ty], mode: BindingMode) -> Scheme {
        let body = self.normalize(ty);
        let mut quantified = BTreeSet::new();
        if mode == BindingMode::Generalizable {
            collect_free(&body, &mut quantified);
            let mut captured = BTreeSet::new();
            for entry in environment {
                collect_free(&self.normalize(entry), &mut captured);
            }
            quantified.retain(|var| !captured.contains(var));
        }
        Scheme { body, quantified }
    }

    /// Copy a scheme with one fresh variable for each quantified variable.
    pub fn instantiate(&mut self, scheme: &Scheme) -> Ty {
        let replacements = scheme
            .quantified
            .iter()
            .map(|&var| (var, self.fresh()))
            .collect();
        substitute(&scheme.body, &replacements)
    }
}

fn collect_free(ty: &Ty, set: &mut BTreeSet<Var>) {
    if let Ty::Var(var) = ty {
        set.insert(*var);
    } else {
        for child in ty.children() {
            collect_free(child, set);
        }
    }
}

fn substitute(ty: &Ty, replacements: &BTreeMap<Var, Ty>) -> Ty {
    if let Ty::Var(var) = ty {
        replacements.get(var).cloned().unwrap_or_else(|| ty.clone())
    } else {
        ty.map_children(|child| substitute(child, replacements))
    }
}

impl Scheme {
    pub(crate) fn body(&self) -> &Ty {
        &self.body
    }
}
