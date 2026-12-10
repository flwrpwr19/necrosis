use std::collections::{BTreeMap, BTreeSet};

use necrosis_diags::Span;
use necrosis_resolve::{SymbolId, Target};
use necrosis_syntax::{Expr, TissueDecl, TomeItem, Type};

use super::{specialize, Checker};
use crate::Ty;

#[derive(Debug, Default)]
pub(super) struct RecordShape {
    fields: BTreeMap<String, Field>,
    complete: bool,
}

#[derive(Debug)]
struct Field {
    ty: Ty,
    span: Span,
}

impl RecordShape {
    pub(super) fn copy_fields(&self) -> Option<impl Iterator<Item = (&Ty, Span)>> {
        self.complete
            .then(|| self.fields.values().map(|field| (&field.ty, field.span)))
    }

    pub(super) fn normalize(mut self, solver: &crate::Solver) -> Self {
        for field in self.fields.values_mut() {
            field.ty = solver.normalize(&field.ty);
        }
        self
    }

    pub(super) fn ordered(
        &self,
        id: SymbolId,
        params: &[String],
        args: &[Ty],
    ) -> Option<Vec<(String, Ty)>> {
        if !self.complete {
            return None;
        }
        let replacements = params
            .iter()
            .map(String::as_str)
            .zip(args.iter().cloned())
            .collect();
        let mut fields: Vec<_> = self.fields.iter().collect();
        fields.sort_unstable_by_key(|(_, field)| field.span.start);
        Some(
            fields
                .into_iter()
                .map(|(name, field)| (name.clone(), specialize(&field.ty, id, &replacements)))
                .collect(),
        )
    }

    pub(super) fn field(
        &self,
        id: SymbolId,
        params: &[String],
        args: &[Ty],
        name: &str,
    ) -> Option<Ty> {
        if !self.complete {
            return None;
        }
        let field = self.fields.get(name)?;
        let replacements = params
            .iter()
            .map(String::as_str)
            .zip(args.iter().cloned())
            .collect();
        Some(specialize(&field.ty, id, &replacements))
    }
}

impl Checker<'_> {
    pub(super) fn register_record(&mut self, item: &TomeItem, span: Span) {
        match item {
            TomeItem::Expose(inner) => self.register_record(&inner.node, span),
            TomeItem::Tissue(decl) => {
                if let Some(id) = self.declaration(&decl.name, span) {
                    self.records.insert(id.0, RecordShape::default());
                    self.generic_names.insert(
                        id.0,
                        decl.generics
                            .iter()
                            .map(|param| param.name.clone())
                            .collect(),
                    );
                }
            }
            _ => {}
        }
    }

    pub(super) fn declare_fields(&mut self, decl: &TissueDecl, span: Span) {
        let Some(id) = self.declaration(&decl.name, span) else {
            return;
        };
        if decl.generics.iter().any(|param| param.bound.is_some()) {
            self.deferred.push(span);
            return;
        }
        self.active_generic_owner = Some(id);
        let mut fields = BTreeMap::<String, Field>::new();
        let mut complete = true;
        for field in &decl.fields {
            let ty = self.annotation(&field.ty, field.span);
            if let Some(previous) = fields.get(&field.name) {
                self.type_error(
                    field.span,
                    format!("field `{}` is declared more than once", field.name),
                    Some(previous.span),
                );
                complete = false;
            } else if let Some(ty) = ty {
                fields.insert(
                    field.name.clone(),
                    Field {
                        ty,
                        span: field.span,
                    },
                );
            } else {
                complete = false;
            }
        }
        self.active_generic_owner = None;
        self.records.insert(id.0, RecordShape { fields, complete });
    }

    pub(super) fn nominal_type(&mut self, id: SymbolId, args: &[Type], span: Span) -> Option<Ty> {
        let arity = self.generic_names[&id.0].len();
        if args.len() != arity {
            let decl = &self.definitions[id.0];
            self.type_error(
                span,
                format!(
                    "`{}` expects {arity} type argument(s), found {}",
                    decl.name,
                    args.len()
                ),
                Some(decl.span),
            );
            return None;
        }
        let args = args
            .iter()
            .map(|ty| self.annotation(ty, span))
            .collect::<Option<_>>()?;
        Some(Ty::Named(id, args))
    }

    pub(super) fn construct_record(
        &mut self,
        name: &String,
        fields: &[(String, Expr)],
        span: Span,
        ret: Option<&Ty>,
    ) -> Option<Ty> {
        let Some(Target::Symbol(id)) = self.target(std::slice::from_ref(name), span) else {
            return self.defer(span);
        };
        if !self.records.contains_key(&id.0) {
            self.type_error(
                span,
                format!("`{name}` is not a record tissue"),
                Some(self.definitions[id.0].span),
            );
            return None;
        }
        if !self.records[&id.0].complete {
            return self.defer(span);
        }

        let args: Vec<_> = self.generic_names[&id.0]
            .iter()
            .map(|_| self.solver.fresh())
            .collect();
        let mut initialized = BTreeSet::new();
        let mut valid = true;
        for (field, value) in fields {
            let actual = self.expr(value, span, ret);
            let expected = self.field_type(id, &args, field, span);
            if !initialized.insert(field.as_str()) {
                let origin = expected.map(|(_, span)| span);
                self.type_error(
                    span,
                    format!("field `{field}` is initialized more than once"),
                    origin,
                );
                valid = false;
            } else if let Some((ty, origin)) = expected {
                valid &= self.check_pair(Some(&ty), actual.as_ref(), span, Some(origin));
            } else {
                valid = false;
            }
        }
        let missing: Vec<_> = self.records[&id.0]
            .fields
            .iter()
            .filter(|(name, _)| !initialized.contains(name.as_str()))
            .map(|(name, field)| (name.clone(), field.span))
            .collect();
        for (field, origin) in missing {
            self.type_lesion(
                "E205",
                span,
                format!("missing field `{field}` in `{name}`"),
                Some(origin),
            );
            valid = false;
        }
        valid.then_some(Ty::Named(id, args))
    }

    pub(super) fn field(
        &mut self,
        base: &Expr,
        name: &str,
        span: Span,
        ret: Option<&Ty>,
    ) -> Option<Ty> {
        let base = self.expr(base, span, ret)?;
        self.field_on_type(&base, name, span)
    }

    pub(super) fn field_on_type(&mut self, base: &Ty, name: &str, span: Span) -> Option<Ty> {
        let normalized = self.solver.normalize(base);
        let mut base = &normalized;
        while let Ty::Ref { inner, .. } | Ty::Owned(inner) = base {
            base = inner;
        }
        self.project_field(base, name, span)
    }

    pub(super) fn project_field(&mut self, base: &Ty, name: &str, span: Span) -> Option<Ty> {
        match base {
            Ty::Named(id, args) => self.field_type(*id, args, name, span).map(|(ty, _)| ty),
            Ty::Var(_) | Ty::Parameter { .. } => self.defer(span),
            other => {
                self.type_error(
                    span,
                    format!("tissue `{other}` has no field `{name}`"),
                    None,
                );
                None
            }
        }
    }

    fn field_type(
        &mut self,
        id: SymbolId,
        args: &[Ty],
        name: &str,
        span: Span,
    ) -> Option<(Ty, Span)> {
        let Some(shape) = self.records.get(&id.0) else {
            return self.defer(span);
        };
        if !shape.complete {
            return self.defer(span);
        }
        let Some(field) = shape.fields.get(name) else {
            let decl = &self.definitions[id.0];
            self.type_lesion(
                "E206",
                span,
                format!("unknown field `{name}` on `{}`", decl.name),
                Some(decl.span),
            );
            return None;
        };
        let replacements = self.generic_names[&id.0]
            .iter()
            .map(String::as_str)
            .zip(args.iter().cloned())
            .collect();
        Some((specialize(&field.ty, id, &replacements), field.span))
    }
}
